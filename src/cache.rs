// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;

use cap_std::fs::Dir;
use serde::Serialize;

use crate::{Artifact, Deployment, Error, Game, Result, files};

// Missing and damaged objects can be fetched again. A signed length mismatch is inconsistent
// metadata even when the bytes have the expected digest.
fn verified_size(cache: &Dir, hash: &str, artifact: Option<&Artifact>) -> Result<Option<u64>> {
    if !files::valid(hash, 64) || artifact.is_some_and(|entry| entry.sha256 != hash) {
        return Err(Error::Record);
    }
    let Some((found, size)) = files::content(cache, hash)? else { return Ok(None) };
    if found != hash {
        return Ok(None);
    }
    if let Some(entry) = artifact {
        entry.check_size(size)?;
    }
    Ok(Some(size))
}

impl Artifact {
    pub(crate) fn cached_size(&self, cache: &Dir) -> Result<Option<u64>> {
        verified_size(cache, &self.sha256, Some(self))
    }
}

pub(crate) fn verify(cache: &Dir, hash: &str, artifact: Option<&Artifact>) -> Result<()> {
    match verified_size(cache, hash, artifact)? {
        Some(_) => Ok(()),
        None if artifact.is_none() => Err(Error::MissingOriginal),
        None => Err(Error::Release("missing or damaged staged file")),
    }
}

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
        self.source(game, None)?.eviction(version)
    }

    /// Remove only reviewed, reproducible objects from the default release.
    pub fn evict(&self, game: Game, version: &str, revision: &str) -> Result<()> {
        self.source(game, None)?.evict(version, revision)
    }
}

impl crate::Source<'_> {
    /// Preview eviction for this selection, excluding current and rollback files.
    pub fn eviction(&self, version: &str) -> Result<Eviction> {
        let _lock = self.store.lock_file("lock", false)?;
        self.evictable(version)
    }

    /// Remove only reviewed, reproducible objects. Refresh the preview after interruption.
    pub fn evict(&self, version: &str, revision: &str) -> Result<()> {
        let _lock = self.store.lock()?;
        let plan = self.evictable(version)?;
        if plan.revision != revision {
            return Err(Error::Stale);
        }
        let cache = files::directory(&self.store.objects())?;
        for hash in plan.objects {
            cache.remove_file(hash)?;
        }
        files::sync(&cache)
    }

    fn evictable(&self, version: &str) -> Result<Eviction> {
        let release = self.release(version, false)?;
        let mut pinned = BTreeSet::new();
        self.store.receipts(|receipt| {
            let saved = receipt.rollback.into_iter().flat_map(|r| r.slots.into_values());
            for item in receipt.slots.into_values().chain(saved) {
                pinned.insert(item.digest);
                pinned.extend(item.original);
            }
        })?;
        let cache = files::directory(&self.store.objects())?;
        let mut objects = Vec::new();
        let mut bytes = 0;
        for item in release.artifacts() {
            if !pinned.insert(item.sha256.clone()) {
                continue;
            }
            if let Some(size) = item.cached_size(&cache)? {
                objects.push(item.sha256.clone());
                bytes += size;
            }
        }
        let revision = files::fingerprint(&(&self.store.base, self.game, &release, &objects, bytes))?;
        Ok(Eviction { objects, bytes, revision })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn an_unavailable_original_is_not_an_unfinished_transaction() {
        let root = tempfile::tempdir().unwrap();
        let cache = files::directory(root.path()).unwrap();
        let hash = files::hash(b"lost original");
        assert!(matches!(verify(&cache, &hash, None), Err(Error::MissingOriginal)));
        fs::write(root.path().join(&hash), "damaged").unwrap();
        assert!(matches!(verify(&cache, &hash, None), Err(Error::MissingOriginal)));
    }

    #[test]
    fn cached_payload_must_also_match_the_signed_length() {
        let root = tempfile::tempdir().unwrap();
        let cache = files::directory(root.path()).unwrap();
        let item = crate::Release::example("demo-1").unwrap().artifacts.remove(0);
        fs::write(root.path().join(&item.sha256), "demo-1").unwrap();
        verify(&cache, &item.sha256, Some(&item)).unwrap();
        let wrong = crate::Artifact { size: Some(5), ..item };
        assert!(matches!(verify(&cache, &wrong.sha256, Some(&wrong)), Err(Error::Release(_))));
    }
}
