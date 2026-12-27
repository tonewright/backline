// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game-local Standalone receipt validation and deployment previews.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::Slot;
use crate::plan::{Change, Observation, Ownership, Receipt};
use crate::store::Record;
use crate::{Deployment, Error, Game, Intent, Placement, Release, Result, RuntimeLayout, files};

impl Receipt {
    pub fn selected(&self, game: Game) -> Option<RuntimeLayout> {
        self.version.as_ref()?;
        if self.runtime.is_some() {
            return None;
        }
        // Only ZZZ had a Standalone default in v1. Validation rejects ambiguous records.
        self.layout.or_else(|| game.runtime_layouts(Placement::GameLocal).first().copied())
    }
}

impl Record {
    // Approval binding and final readback follow the same policy as the initial scan.
    pub(crate) fn strict_layout(&self, next: Option<RuntimeLayout>) -> bool {
        self.target.game.strict_layout(self.current.layout.or(next))
    }

    pub(crate) fn validate_layout(&self) -> Result<()> {
        let old = &self.current;
        let game = self.target.game;
        if old.slots.keys().any(|&slot| !game.runtime_slot(slot))
            || old.version.is_none() != old.slots.is_empty() {
            return Err(Error::Record);
        }
        match (self.format, old.layout) {
            (1, None) if old.version.is_none() || game.is_example() => return Ok(()),
            // Never reinterpret a layout-less WuWa deployment as Standalone.
            (1, None) if old.runtime.is_some() || game.spec().accepts_layoutless_local => {}
            (2, Some(layout)) if old.version.is_some()
                && game.runtime_layouts(self.target.placement).contains(&layout) => {}
            _ => return Err(Error::Record),
        }
        check_slots(game, &old.slots)
    }

    pub(crate) fn desired(&self, store: &Deployment, intent: &Intent, installed: bool) -> Result<Option<Release>> {
        let game = self.target.game;
        let old = &self.current;
        let current = || old.version.as_deref().ok_or(Error::Setup("nothing to repair"));
        let (version, layout) = match intent {
            Intent::Install { release, layout } => {
                if old.version.is_some() || !old.slots.is_empty()
                    || !game.runtime_layouts(self.target.placement).contains(layout) {
                    return Err(Error::Blocked);
                }
                (release.as_str(), Some(*layout))
            }
            Intent::Ensure { release } => (release.as_str(), old.layout),
            Intent::Repair => (current()?, old.layout),
            Intent::Disable | Intent::Remove => return Ok(None),
        };
        let release = store.source(game, layout)?.release(version, installed)?;
        if game.strict_layout(old.layout) && old.version.as_deref() == Some(version) {
            exact(&release, &old.slots)?;
        }
        Ok(Some(release))
    }
}

fn check_slots(game: Game, slots: &BTreeMap<Slot, Ownership>) -> Result<()> {
    if !slots.contains_key(&Slot::D3d12) || !slots.contains_key(&Slot::Compiler)
        || game.strict_standalone() && !slots.contains_key(&Slot::Schema) {
        return Err(Error::Record);
    }
    for (slot, item) in slots {
        if !game.slots().contains(slot) || !files::valid(&item.digest, 64)
            || item.borrowed && !matches!(slot, Slot::Schema | Slot::Compiler)
            || item.original.as_ref().is_some_and(|hash| *slot != Slot::Compiler || item.borrowed || !files::valid(hash, 64)) {
            return Err(Error::Record);
        }
    }
    Ok(())
}

fn exact(release: &Release, slots: &BTreeMap<Slot, Ownership>) -> Result<()> {
    if release.artifacts().len() != slots.len() || release.artifacts().iter().any(|entry| {
        slots.get(&entry.slot).is_none_or(|owned| owned.digest != entry.sha256)
    }) {
        return Err(Error::Release("signed layout differs from receipt"));
    }
    Ok(())
}

/// Before and after a ready explicit game-local operation, including unchanged support files.
#[derive(Clone, Debug, Serialize)]
pub struct LayoutPreview {
    /// Observed bytes and current receipt.
    pub before: LayoutImage,
    /// Expected bytes and receipt after success.
    pub after: LayoutImage,
}

/// Occupied local slots and restoration obligations. Absent keys mean absent files.
#[derive(Clone, Debug, Serialize)]
pub struct LayoutImage {
    /// Selected layout, absent before installation or after removal.
    pub layout: Option<RuntimeLayout>,
    /// Exact runtime version.
    pub release: Option<String>,
    /// Fixed destination basenames mapped to SHA-256 digests.
    pub files: BTreeMap<&'static str, String>,
    /// Pre-existing support files excluded from ownership.
    pub borrowed: Vec<&'static str>,
    /// Original compiler digest retained for removal.
    pub original_compiler: Option<String>,
}

impl LayoutImage {
    fn new(game: Game, receipt: &Receipt, files: BTreeMap<&'static str, String>) -> Self {
        Self {
            layout: receipt.selected(game),
            release: receipt.version.clone(),
            files,
            borrowed: receipt.slots.iter().filter(|(_, o)| o.borrowed).map(|(slot, _)| slot.name()).collect(),
            original_compiler: receipt.slots.get(&Slot::Compiler).and_then(|o| o.original.clone()),
        }
    }
}

impl LayoutPreview {
    pub(crate) fn new(game: Game, old: &Receipt, next: &Receipt, seen: &Observation, changes: &[Change]) -> Self {
        let before = LayoutImage::new(game, old, seen.inventory());
        let mut files = before.files.clone();
        for change in changes {
            match &change.after {
                Some(hash) => { files.insert(change.slot.name(), hash.clone()); }
                None => { files.remove(change.slot.name()); }
            }
        }
        Self { before, after: LayoutImage::new(game, next, files) }
    }
}
