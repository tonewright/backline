// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game-local runtime selection and proof of a reversible layout change.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::plan::{Change, Observation, Ownership, Receipt};
use crate::release::Slot;
use crate::store::Record;
use crate::{Deployment, Error, Game, Intent, Placement, Release, Result, files, release, transaction};

/// Runtime files installed beside the client. A layout never selects a different game.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeLayout {
    /// DXGI proxy, D3D12 stub and startup module.
    Proxy,
    /// Single D3D12 runtime with no DXGI or startup module.
    Standalone,
}

impl Game {
    /// Supported local layouts in default-first order. Empty for other placements.
    pub fn runtime_layouts(self, placement: Placement) -> &'static [RuntimeLayout] {
        use RuntimeLayout::*;
        match (self, placement) {
            (Self::Wuwa, Placement::GameLocal) => &[Proxy, Standalone],
            (Self::Zzz, Placement::GameLocal) => &[Standalone],
            _ => &[],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Rollback {
    pub version: String,
    pub slots: BTreeMap<Slot, Ownership>,
}

impl Receipt {
    pub fn selected(&self, game: Game) -> Option<RuntimeLayout> {
        self.version.as_ref()?;
        if self.runtime.is_some() {
            return None;
        }
        self.layout.or_else(|| game.runtime_layouts(Placement::GameLocal).first().copied())
    }

    pub fn rollback_for(&self, intent: &Intent) -> Result<Option<Rollback>> {
        match intent {
            Intent::MigrateLayout { .. } => Ok(Some(Rollback {
                version: self.version.clone().ok_or(Error::Blocked)?,
                slots: self.slots.clone(),
            })),
            Intent::RollbackLayout | Intent::Remove => Ok(None),
            _ => Ok(self.rollback.clone()),
        }
    }
}

impl Record {
    pub(crate) fn validate_layout(&self) -> Result<()> {
        let old = &self.current;
        let Some(layout) = old.layout else {
            return if self.format == 1 && old.rollback.is_none() { Ok(()) } else { Err(Error::Record) };
        };
        if self.format != 2 || !self.target.game.runtime_layouts(self.target.placement).contains(&layout)
            || old.version.is_none() || old.external.is_some() || !old.addons.is_empty() {
            return Err(Error::Record);
        }
        if self.target.game == Game::Wuwa {
            check_slots(layout, &old.slots)?;
        }
        if let Some(saved) = &old.rollback {
            if self.target.game != Game::Wuwa || layout != RuntimeLayout::Standalone {
                return Err(Error::Record);
            }
            check_slots(RuntimeLayout::Proxy, &saved.slots)?;
            for slot in [Slot::Compiler, Slot::Schema] {
                let prior = &saved.slots[&slot];
                let now = &old.slots[&slot];
                if prior.borrowed != now.borrowed || prior.original != now.original
                    || prior.borrowed && prior.digest != now.digest {
                    return Err(Error::Record);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn desired(&self, store: &Deployment, intent: &Intent, installed: bool) -> Result<Option<Release>> {
        let game = self.target.game;
        let old = &self.current;
        let current = || old.version.as_deref().ok_or(Error::Setup("nothing to repair"));
        let (version, layout) = match intent {
            Intent::Install { release, layout } => {
                if old.version.is_some() || !old.slots.is_empty() || !old.addons.is_empty()
                    || !game.runtime_layouts(self.target.placement).contains(layout) {
                    return Err(Error::Blocked);
                }
                (release.as_str(), Some(*layout))
            }
            Intent::MigrateLayout { .. } | Intent::RollbackLayout => {
                return self.transition(store, intent).map(Some);
            }
            Intent::Migrate { .. } | Intent::SetAddon { .. } if old.layout.is_some() => return Err(Error::Blocked),
            Intent::Ensure { release } | Intent::Migrate { release, .. } => (release.as_str(), old.layout),
            Intent::Repair | Intent::SetAddon { .. } => (current()?, old.layout),
            Intent::Disable | Intent::Remove | Intent::Delegate { .. } | Intent::Reclaim { .. } => return Ok(None),
        };
        let release = store.source(game, layout)?.release(version, installed)?;
        if game == Game::Wuwa && old.layout.is_some() && old.version.as_deref() == Some(version) {
            exact(&release, &old.slots)?;
        }
        Ok(Some(release))
    }

    fn transition(&self, store: &Deployment, intent: &Intent) -> Result<Release> {
        use RuntimeLayout::*;
        let old = &self.current;
        if self.target.game != Game::Wuwa || self.target.placement != Placement::GameLocal || !old.addons.is_empty() {
            return Err(Error::Blocked);
        }
        let version = old.version.as_deref().ok_or(Error::Blocked)?;
        let (from, to, target) = match (intent, old.selected(Game::Wuwa), &old.rollback) {
            (Intent::MigrateLayout { layout: Standalone }, Some(Proxy), None) => (Proxy, Standalone, version),
            (Intent::RollbackLayout, Some(Standalone), Some(saved)) => (Standalone, Proxy, saved.version.as_str()),
            _ => return Err(Error::Blocked),
        };
        check_slots(from, &old.slots).map_err(|_| Error::Setup("a complete owned layout is required"))?;
        let index = store.source(Game::Wuwa, Some(from))?.index(false)?;
        let previous = release::select(&index, Game::Wuwa, version, Some(from))?;
        let next = release::select(&index, Game::Wuwa, target, Some(to))?;
        exact(&previous, &old.slots)?;
        if let Some(saved) = &old.rollback {
            exact(&next, &saved.slots)?;
        }

        // Check the union before journaling, including retained and borrowed dependencies.
        let cache = files::directory(&store.objects())?;
        let additional = next.artifacts().iter().filter(|a| previous.artifact(a.slot) != Some(*a));
        for entry in previous.artifacts().iter().chain(additional) {
            transaction::verify(&cache, &entry.sha256, Some(entry))?;
        }
        if let Some(original) = &old.slots[&Slot::Compiler].original {
            transaction::verify(&cache, original, None)?;
        }
        Ok(next)
    }
}

fn check_slots(layout: RuntimeLayout, slots: &BTreeMap<Slot, Ownership>) -> Result<()> {
    for &slot in Slot::all(Game::Wuwa) {
        let required = layout == RuntimeLayout::Proxy || !matches!(slot, Slot::Startup | Slot::Dxgi);
        if slots.contains_key(&slot) != required {
            return Err(Error::Record);
        }
    }
    for (slot, item) in slots {
        if !Slot::all(Game::Wuwa).contains(slot) || !files::valid(&item.digest, 64)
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

impl Intent {
    pub(crate) fn transition(&self) -> bool {
        matches!(self, Self::MigrateLayout { .. } | Self::RollbackLayout)
    }
}

/// Before and after a ready explicit WuWa operation, including unchanged support files.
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
    fn new(receipt: &Receipt, files: BTreeMap<&'static str, String>) -> Self {
        Self {
            layout: receipt.selected(Game::Wuwa),
            release: receipt.version.clone(),
            files,
            borrowed: receipt.slots.iter().filter(|(_, o)| o.borrowed).map(|(slot, _)| slot.name()).collect(),
            original_compiler: receipt.slots.get(&Slot::Compiler).and_then(|o| o.original.clone()),
        }
    }
}

impl LayoutPreview {
    pub(crate) fn new(old: &Receipt, next: &Receipt, seen: &Observation, changes: &[Change]) -> Self {
        let before = LayoutImage::new(old, seen.inventory());
        let mut files = before.files.clone();
        for change in changes {
            match &change.after {
                Some(hash) => { files.insert(change.slot.name(), hash.clone()); }
                None => { files.remove(change.slot.name()); }
            }
        }
        Self { before, after: LayoutImage::new(next, files) }
    }
}

impl Observation {
    pub(crate) fn inventory(&self) -> BTreeMap<&'static str, String> {
        self.files.iter().map(|(slot, hash)| (slot.name(), hash.clone())).collect()
    }
}
