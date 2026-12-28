// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{contents, directory};
use crate::{Deployment, Error, Game, Result, files};

/// Explicit garbage collection for one game's private runtime copies.
#[derive(Debug, Serialize)]
pub struct Collection {
    /// Unreferenced, unchanged bundles, including interrupted copies. Values list remaining files.
    pub removable: BTreeMap<String, Vec<String>>,
    /// Unreferenced directories containing unknown or modified files. Always preserved.
    pub preserved: Vec<String>,
    /// Approval for precisely this inventory.
    pub revision: String,
}

impl Deployment {
    /// Find reclaimable runtime directories. This is separate from staged object eviction.
    pub fn collection(&self, game: Game) -> Result<Collection> {
        let _lock = self.lock()?;
        self.collectible(game)
    }

    /// Recheck references and bytes, then delete only approved files. Re-preview after interruption.
    pub fn collect(&self, game: Game, revision: &str) -> Result<()> {
        let _lock = self.lock()?;
        let plan = self.collectible(game)?;
        if revision != plan.revision {
            return Err(Error::Stale);
        }
        let base = files::directory(&self.base)?;
        for (id, names) in plan.removable {
            self.idle(game)?;
            if let Some(dir) = directory(&base, &id)? {
                for name in names {
                    dir.remove_file(name)?;
                }
                files::sync(&dir)?;
                drop(dir);
                base.remove_dir(format!("runtime-{id}"))?;
                files::sync(&base)?;
            }
            base.remove_file(format!("runtime-{id}.json"))?;
        }
        files::sync(&base)
    }

    fn collectible(&self, game: Game) -> Result<Collection> {
        self.idle(game)?;
        let mut pinned = BTreeSet::new();
        self.receipts(|receipt| {
            if let Some(runtime) = receipt.runtime {
                pinned.insert(runtime.id);
            }
        })?;
        let base = files::directory(&self.base)?;
        let mut removable = BTreeMap::new();
        let mut preserved = Vec::new();
        let mut partials = BTreeMap::new();
        for entry in base.entries()? {
            let name = entry?.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_prefix("runtime-"))
                .and_then(|n| n.strip_suffix(".json")).filter(|id| files::valid_digest(id)) else { continue };
            if pinned.contains(id) {
                continue;
            }
            let inventory = self.inventory(id)?.ok_or(Error::Record)?;
            if inventory.game != game {
                continue;
            }
            let mut names = Vec::new();
            if let Some(dir) = directory(&base, id)? {
                let observed = contents(&dir, &inventory, id)?;
                if observed.unexpected || inventory.entries().any(|(name, hash)| {
                    observed.present.get(name).is_some_and(|seen| seen != hash)
                }) {
                    preserved.push(id.to_owned());
                    continue;
                }
                if let Some(hash) = observed.partial {
                    names.push(format!(".backline-{id}.tmp"));
                    partials.insert(id.to_owned(), hash);
                }
                names.extend(observed.present.into_keys());
            }
            removable.insert(id.to_owned(), names);
        }
        preserved.sort();
        let revision = files::fingerprint(&(&self.base, game, &removable, &preserved, partials))?;
        Ok(Collection { removable, preserved, revision })
    }
}
