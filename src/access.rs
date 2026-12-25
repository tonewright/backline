// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{File, OpenOptions, TryLockError};

use crate::store::Record;
use crate::{Deployment, Error, Game, Installation, Result};

/// A cooperative reader lease. Drop before preparing a start or requesting a write.
#[must_use]
pub struct ReadGuard {
    _locks: Locks,
    store: Deployment,
    game: Game,
}

impl ReadGuard {
    /// Check for a game started by someone outside the cooperating group between reads.
    pub fn check(&self) -> Result<()> {
        self.store.idle(self.game)
    }
}

pub(crate) struct Locks {
    _registry: File,
    _image: File,
    _destination: File,
    _prefix: Option<File>,
}

impl Deployment {
    pub(crate) fn lock(&self) -> Result<File> {
        self.lock_file("lock", true)
    }

    pub(crate) fn lock_file(&self, name: &str, exclusive: bool) -> Result<File> {
        let handle = OpenOptions::new().create(true).truncate(false).read(true).write(true)
            .open(self.base.join(name))?;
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
        let (locks, record) = self.access(false, false)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        let guard = ReadGuard { _locks: locks, store: self.store.clone(), game: record.target.game };
        guard.check()?;
        Ok(guard)
    }

    pub(crate) fn access(&self, exclusive: bool, starting: bool) -> Result<(Locks, Record)> {
        // Registry changes and new release metadata require the exclusive side of this lock.
        let registry = self.store.lock_file("lock", false)?;
        let destination = self.store.lock_file(&format!("{}.lock", &self.id[..64]), exclusive)?;
        let record = self.record()?;
        // Publishing a content-addressed runtime may affect multiple destinations for one game.
        let publishing = exclusive && record.target.placement == crate::Placement::ManagedExternal;
        let image = self.store.lock_file(&format!("images-{:?}.lock", record.target.game), starting || publishing)?;
        let prefix = record.view.prefix_identity
            .map(|[volume, index]| self.store.lock_file(&format!("prefix-{volume}-{index}.lock"), exclusive))
            .transpose()?;
        Ok((Locks { _registry: registry, _image: image, _destination: destination, _prefix: prefix }, record))
    }
}
