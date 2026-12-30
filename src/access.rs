// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{File, OpenOptions, TryLockError};

use crate::store::Record;
use crate::{Deployment, Error, Game, Installation, Result, Snapshot, Status, Target, View, files};

/// One verified binding and the other IDs sharing its physical deployment.
#[derive(Debug, serde::Serialize)]
pub struct Registration {
    /// Opaque selected binding ID.
    pub id: String,
    /// The original registered paths, environment, game and placement.
    pub target: Target,
    /// Volume and file identity of the physical client directory.
    pub directory_identity: [u64; 2],
    /// Guest paths and identities verified at the time of the read.
    pub view: View,
    /// All current binding IDs, including this selection.
    pub bindings: Vec<String>,
}

/// A cooperative reader lease. Drop before preparing a start or requesting a write.
#[must_use]
pub struct ReadGuard {
    _locks: Locks,
    install: Installation,
    record: Record,
}

impl ReadGuard {
    /// Check for a game started by someone outside the cooperating group between reads.
    pub fn check(&self) -> Result<()> {
        self.install.store.idle(self.record.target.game)
    }

    /// Committed game-local selection in this lease. Check registration and files separately.
    pub fn origin(&self) -> Option<crate::RuntimeOrigin> {
        self.record.origin()
    }

    /// Reopen the registered target and verify its physical and guest mappings under this guard.
    pub fn registration(&self) -> Result<Registration> {
        self.check()?;
        self.install.verified_registration(&self.record)
    }

    /// Inspect the verified selection before constructing a command. Grants no start permission.
    /// Compare the reservation's activation with this preview before dispatch.
    pub fn preview_activation(&self, profile: &crate::LaunchProfile) -> Result<crate::Activation> {
        if self.record.target.placement != crate::Placement::ManagedExternal {
            return Err(Error::Blocked);
        }
        let opened = self.install.opened(&self.record, false)?;
        let (_, activation) = self.install.activation_revision(&self.record, &opened, Some(profile))?;
        activation.ok_or(Error::Blocked)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Read,
    Review,
    Write,
    Registry,
    InspectRetirement,
    Retire,
    Launch,
    // Clean up existing holds even when a deployment can no longer be started.
    Observe,
}

pub(crate) struct Locks<L = File> {
    _registry: L,
    _image: L,
    _destination: L,
    _prefix: Option<L>,
}

fn image_name(game: Game) -> String {
    format!("images-{game:?}.lock")
}

pub(crate) fn destination_name(key: &str) -> String {
    format!("{key}.lock")
}

impl Deployment {
    pub(crate) fn image_lock(&self, game: Game, exclusive: bool) -> Result<File> {
        self.lock_file(&image_name(game), exclusive)
    }

    pub(crate) fn destination_lock(&self, key: &str, exclusive: bool) -> Result<File> {
        self.lock_file(&destination_name(key), exclusive)
    }

    pub(crate) fn lock(&self) -> Result<File> {
        self.lock_file("lock", true)
    }

    pub(crate) fn lock_file(&self, name: &str, exclusive: bool) -> Result<File> {
        let handle = OpenOptions::new().create(true).truncate(false).read(true).write(true)
            .open(self.base.join(name))?;
        Self::acquire(handle, exclusive)
    }

    pub(crate) fn acquire(handle: File, exclusive: bool) -> Result<File> {
        let locked = if exclusive { handle.try_lock() } else { handle.try_lock_shared() };
        locked.map_err(|e| match e {
            TryLockError::WouldBlock => Error::Busy,
            TryLockError::Error(e) => Error::Io(e),
        })?;
        Ok(handle)
    }
}

impl Installation {
    /// Hold a shared lease during bounded product reads. Deny new starts and writes until drop.
    pub fn read_guard(&self) -> Result<ReadGuard> {
        let (locks, record) = self.access(Mode::Review)?;
        record.require_settled()?;
        let guard = ReadGuard { _locks: locks, install: self.clone(), record };
        guard.check()?;
        Ok(guard)
    }

    /// Verify the selected binding and sample its committed status under shared locks, even during Play.
    /// Uses the supplied snapshot without observing or changing a hold. Does not inspect deployed files.
    /// Rejects pending or quarantined records. The returned values grant no lease or permission to act.
    pub fn registration_status(&self, snapshot: &Snapshot) -> Result<(Registration, Status)> {
        let dir = files::directory(&self.store.base)?;
        // Subordinate locks are created lazily and never removed. If a first user creates one
        // while we sample, discard the result. Never create a lock file just to display status.
        let mut absent = Vec::new();
        let (_locks, record) = self.access_with(Mode::Review, |name, exclusive| {
            if exclusive {
                return Err(Error::Blocked);
            }
            match files::open(&dir, name)? {
                Some(file) => Deployment::acquire(file, false).map(Some),
                None if name == "lock" => Err(Error::Record),
                None => {
                    absent.push(name.to_owned());
                    Ok(None)
                }
            }
        })?;
        record.require_settled()?;
        let registration = self.verified_registration(&record)?;
        let status = self.status_from(record, snapshot)?;
        for name in absent {
            if files::open(&dir, &name)?.is_some() {
                return Err(Error::Busy);
            }
        }
        Ok((registration, status))
    }

    fn verified_registration(&self, record: &Record) -> Result<Registration> {
        self.verified_target(record)?;
        let id = self.id().to_owned();
        Ok(Registration {
            bindings: record.bindings(&id), id, target: record.target.clone(),
            directory_identity: record.identity, view: record.view.clone(),
        })
    }

    pub(crate) fn access(&self, mode: Mode) -> Result<(Locks, Record)> {
        self.access_with(mode, |name, exclusive| self.store.lock_file(name, exclusive))
    }

    fn access_with<L>(&self, mode: Mode, mut lock: impl FnMut(&str, bool) -> Result<L>) -> Result<(Locks<L>, Record)> {
        if !matches!(mode, Mode::Read | Mode::Observe) {
            self.store.check_store(self.game)?;
        }
        let key = self.key();
        let exclusive = !matches!(mode, Mode::Read | Mode::Review | Mode::InspectRetirement);
        let registry = lock("lock", matches!(mode, Mode::Registry | Mode::Retire))?;
        let destination = lock(&destination_name(key), exclusive)?;
        let record = self.record()?;
        if record.quarantine.is_some() && !matches!(mode, Mode::InspectRetirement | Mode::Retire) {
            return Err(Error::Quarantined);
        }
        let publishing = exclusive && record.target.placement == crate::Placement::ManagedExternal;
        let starting = matches!(mode, Mode::Launch | Mode::Observe);
        let image = lock(&image_name(self.game), starting || publishing)?;
        let prefix = record.view.prefix_identity
            .map(|[volume, index]| lock(&format!("prefix-{volume}-{index}.lock"), exclusive))
            .transpose()?;
        let locks = Locks {
            _registry: registry, _image: image, _destination: destination, _prefix: prefix,
        };
        Ok((locks, record))
    }
}
