// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::{fs::File, io, path::Path, sync::Arc};

use crate::{Deployment, Error, Game, Result, files, store::Record};

/// One bounded discovery pass. Keeps registrations stable and prevents cooperating starts.
#[must_use]
pub struct DiscoveryGuard {
    store: Deployment,
    game: Game,
    locks: Arc<(File, File)>,
}

/// Physical lookup before executable validation. Drop before registering or requesting a write.
#[must_use]
pub struct LookupGuard {
    _survey: Arc<(File, File)>,
    _destination: Option<File>,
    identity: Option<[u64; 2]>,
    bindings: Vec<String>,
}

impl LookupGuard {
    /// Physical client directory, absent for a parent without the game's nested directory.
    pub fn directory_identity(&self) -> Option<[u64; 2]> {
        self.identity
    }

    /// All current bindings for this physical directory. Empty never grants write permission.
    pub fn bindings(&self) -> &[String] {
        &self.bindings
    }
}

impl Deployment {
    /// Check activity once before surveying folders or manifests. Call [DiscoveryGuard::lookup]
    /// for each candidate before reading its files.
    pub fn discovery_guard(&self, game: Game) -> Result<DiscoveryGuard> {
        let registry = self.lock_file("lock", false)?;
        let image = self.image_lock(game, false)?;
        self.idle(game)?;
        Ok(DiscoveryGuard { store: self.clone(), game, locks: Arc::new((registry, image)) })
    }

    /// Check activity and guard a single root without registering it or selecting a prefix.
    pub fn lookup_guarded(&self, game: Game, root: impl AsRef<Path>) -> Result<LookupGuard> {
        self.discovery_guard(game)?.lookup(root)
    }
}

impl DiscoveryGuard {
    /// Recheck for a game started outside the cooperating group between batches of reads.
    pub fn check(&self) -> Result<()> {
        self.store.idle(self.game)
    }

    /// Acquire a shared destination lock for an existing registration, including path aliases.
    /// This guard covers the installation only. Use a binding's read guard for prefix reads.
    pub fn lookup(&self, root: impl AsRef<Path>) -> Result<LookupGuard> {
        let mut guard = LookupGuard {
            _survey: self.locks.clone(), _destination: None, identity: None, bindings: Vec::new(),
        };
        if !root.as_ref().is_absolute() {
            return Err(Error::Setup("expected an absolute installation root"));
        }
        let dir = files::directory(root.as_ref())?;
        let (_, identity) = match self.game.binaries(dir) {
            Err(Error::Io(e)) if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
                return Ok(guard);
            }
            other => other?,
        };
        guard.identity = Some(identity);
        let key = files::fingerprint(&identity)?;
        // The registry lease excludes registration and detachment. Avoid creating a lock
        // file for every unrelated game in a Steam library.
        match self.store.base.join(format!("{key}.json")).symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(guard),
            other => other?,
        };
        guard._destination = Some(self.store.destination_lock(&key, false)?);
        let record = Record::load(&self.store, &key)?.ok_or(Error::Stale)?;
        if record.target.game != self.game || record.identity != identity {
            return Err(Error::Stale);
        }
        if record.quarantine.is_some() {
            return Err(Error::Quarantined);
        }
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        guard.bindings = record.bindings(&format!("{key}{}", record.epoch));
        Ok(guard)
    }
}
