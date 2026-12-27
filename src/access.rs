// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{File, OpenOptions, TryLockError};

use crate::store::Record;
use crate::{Deployment, Error, Game, Installation, Result, Target, View};

/// One verified binding and the other IDs sharing its physical deployment.
#[derive(Debug, serde::Serialize)]
pub struct Registration {
    /// Opaque selected binding ID.
    pub id: String,
    /// The original registered paths, environment, game and placement.
    pub target: Target,
    /// Volume and file identity of the physical client directory.
    pub directory_identity: [u64; 2],
    /// Guest paths and identities rechecked under this lease.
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

    /// Reopen the registered target and verify its physical and guest mappings under this guard.
    pub fn registration(&self) -> Result<Registration> {
        let record = &self.record;
        self.install.opened(record, false)?;
        let id = self.install.id().to_owned();
        Ok(Registration {
            bindings: record.bindings(&id), id, target: record.target.clone(),
            directory_identity: record.identity, view: record.view.clone(),
        })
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

pub(crate) struct Locks {
    _registry: File,
    _image: File,
    _destination: File,
    _prefix: Option<File>,
}

impl Deployment {
    pub(crate) fn image_lock(&self, game: Game, exclusive: bool) -> Result<File> {
        self.lock_file(&format!("images-{game:?}.lock"), exclusive)
    }

    pub(crate) fn destination_lock(&self, key: &str, exclusive: bool) -> Result<File> {
        self.lock_file(&format!("{key}.lock"), exclusive)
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
        let (locks, record) = self.access(Mode::Read)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        let guard = ReadGuard { _locks: locks, install: self.clone(), record };
        guard.check()?;
        Ok(guard)
    }

    pub(crate) fn access(&self, mode: Mode) -> Result<(Locks, Record)> {
        let key = &self.id[..64];
        let turn = if !self.game.spec().custody || matches!(mode, Mode::Read | Mode::Observe) {
            None
        } else {
            Some(crate::custody::Turn::take(&self.store, key)?)
        };
        let exclusive = !matches!(mode, Mode::Read | Mode::Review | Mode::InspectRetirement);
        let registry = self.store.lock_file("lock", matches!(mode, Mode::Registry | Mode::Retire))?;
        let destination = self.store.destination_lock(key, exclusive)?;
        let mut record = self.record()?;
        if record.quarantine.is_some() && !matches!(mode, Mode::InspectRetirement | Mode::Retire) {
            return Err(Error::Quarantined);
        }
        let publishing = exclusive && record.target.placement == crate::Placement::ManagedExternal;
        let starting = matches!(mode, Mode::Launch | Mode::Observe);
        let image = self.store.image_lock(self.game, starting || publishing)?;
        let prefix = record.view.prefix_identity
            .map(|[volume, index]| self.store.lock_file(&format!("prefix-{volume}-{index}.lock"), exclusive))
            .transpose()?;
        if let Some(mut turn) = turn {
            let empty = matches!(mode, Mode::InspectRetirement | Mode::Retire) && record.pending.is_none()
                && record.current.version.is_none() && record.current.external.is_none()
                && record.current.slots.is_empty() && record.current.addons.is_empty();
            turn.validate(record.identity, empty)?;
            record.check_custody(&turn)?;
            record.custody = Some(turn);
        }
        let locks = Locks {
            _registry: registry, _image: image, _destination: destination, _prefix: prefix,
        };
        Ok((locks, record))
    }
}
