// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use serde::Serialize;

use crate::{Deployment, Error, Game, Result, files};

/// Reclaimable verified release artifacts. Each object can be fetched again independently.
#[derive(Debug, Serialize)]
pub struct Eviction {
    /// Digests eligible for removal.
    pub objects: Vec<String>,
    /// Logical bytes across these objects.
    pub bytes: u64,
    /// Approval required to remove this exact set.
    pub revision: String,
}

impl Deployment {
    /// Preview eviction of verified artifacts belonging to one accepted release.
    pub fn eviction(&self, game: Game, version: &str) -> Result<Eviction> {
        let _lock = self.lock_file("lock", false)?;
        self.evictable(game, version)
    }

    /// Remove only reviewed, reproducible objects. Refresh the preview after interruption.
    pub fn evict(&self, game: Game, version: &str, revision: &str) -> Result<()> {
        let _lock = self.lock()?;
        let plan = self.evictable(game, version)?;
        if plan.revision != revision {
            return Err(Error::Stale);
        }
        let cache = files::directory(&self.objects())?;
        for hash in plan.objects {
            cache.remove_file(hash)?;
        }
        files::sync(&cache)
    }

    fn evictable(&self, game: Game, version: &str) -> Result<Eviction> {
        let release = self.release(game, version, false)?;
        let mut pinned = BTreeSet::new();
        self.receipts(|receipt| {
            for item in receipt.slots.into_values() {
                pinned.insert(item.digest);
                pinned.extend(item.original);
            }
        })?;
        let cache = files::directory(&self.objects())?;
        let mut objects = Vec::new();
        let mut bytes = 0;
        for item in release.artifacts() {
            if !pinned.insert(item.sha256.clone()) {
                continue;
            }
            if let Some((hash, size)) = files::content(&cache, &item.sha256)? && hash == item.sha256 {
                item.check_size(size)?;
                objects.push(hash);
                bytes += size;
            }
        }
        let revision = files::fingerprint(&(&self.base, game, &release, &objects, bytes))?;
        Ok(Eviction { objects, bytes, revision })
    }

    pub(crate) fn receipts(&self, mut visit: impl FnMut(crate::plan::Receipt)) -> Result<()> {
        for entry in std::fs::read_dir(&self.base)? {
            let name = entry?.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(key) = name.strip_suffix(".json").filter(|s| files::valid(s, 64)) else { continue };
            let record: crate::store::Record = files::record(&self.base, name)?.ok_or(Error::Record)?;
            if record.format != 1 || files::fingerprint(&record.identity)? != key {
                return Err(Error::Record);
            }
            if record.pending.is_some() {
                return Err(Error::RecoveryRequired);
            }
            record.validate_placement()?;
            visit(record.current);
        }
        Ok(())
    }
}
