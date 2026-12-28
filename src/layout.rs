// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Game-local Standalone receipt validation and deployment previews.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::catalog::Slot;
use crate::plan::{Change, Observation, Ownership, Receipt};
use crate::store::Record;
use crate::{Deployment, Error, Game, Intent, Placement, Release, Result, RuntimeLayout, files};

pub(crate) const LAYOUTLESS_FORMAT: u32 = 1;
const SIGNED_STANDALONE_FORMAT: u32 = 2;
const DEVELOPMENT_FORMAT: u32 = 3;

impl Receipt {
    pub(crate) fn format(&self) -> u32 {
        if self.development.is_some() {
            DEVELOPMENT_FORMAT
        } else if self.layout.is_some() {
            SIGNED_STANDALONE_FORMAT
        } else {
            LAYOUTLESS_FORMAT
        }
    }

    pub fn installed(&self) -> bool {
        self.version.is_some() || self.development.is_some()
    }

    pub fn selected(&self, game: Game) -> Option<RuntimeLayout> {
        if !self.installed() {
            return None;
        }
        if self.runtime.is_some() {
            return None;
        }
        // Only ZZZ had a Standalone default in v1. Validation rejects ambiguous records.
        game.supports_standalone(Placement::GameLocal).then_some(RuntimeLayout::Standalone)
    }
}

impl Record {
    pub(crate) fn origin(&self) -> Option<crate::RuntimeOrigin> {
        self.current.selected(self.target.game)?;
        crate::RuntimeOrigin::from_parts(&self.current.version, &self.current.development)
    }

    pub(crate) fn validate_layout(&self) -> Result<()> {
        let old = &self.current;
        let game = self.target.game;
        if old.slots.keys().any(|&slot| !game.runtime_slot(slot))
            || old.installed() == old.slots.is_empty()
            || old.development.is_some() != (self.format == DEVELOPMENT_FORMAT) {
            return Err(Error::Record);
        }
        match (self.format, old.layout) {
            (LAYOUTLESS_FORMAT, None) if old.version.is_none() || game.is_example() => return Ok(()),
            // Never reinterpret a layout-less WuWa deployment as Standalone.
            (LAYOUTLESS_FORMAT, None) if old.runtime.is_some() || game.spec().accepts_layoutless_local => {}
            (SIGNED_STANDALONE_FORMAT, Some(RuntimeLayout::Standalone)) if old.version.is_some()
                && game.supports_standalone(self.target.placement) => {}
            (DEVELOPMENT_FORMAT, Some(RuntimeLayout::Standalone)) if old.version.is_none() && old.runtime.is_none()
                && old.development.as_ref().is_some_and(|id| id.valid())
                && old.slots.contains_key(&Slot::Schema)
                && game.supports_standalone(self.target.placement) => {}
            _ => return Err(Error::Record),
        }
        check_slots(game, &old.slots)
    }

    pub(crate) fn desired(&self, store: &Deployment, intent: &Intent, installed: bool) -> Result<Option<Release>> {
        let game = self.target.game;
        let old = &self.current;
        if old.development.is_some() && !matches!(intent, Intent::Remove | Intent::ReturnToSigned { .. }) {
            return Err(Error::Blocked);
        }
        let current = || old.version.as_deref().ok_or(Error::Setup("nothing to repair"));
        let version = match intent {
            Intent::Install { release } => {
                if old.version.is_some() || !game.supports_standalone(self.target.placement) {
                    return Err(Error::Blocked);
                }
                release.as_str()
            }
            Intent::Ensure { release } => release.as_str(),
            Intent::ReturnToSigned { release } if old.development.is_some() => release.as_str(),
            Intent::SelectDevelopment { .. } | Intent::ReturnToSigned { .. } => return Err(Error::Blocked),
            Intent::Repair => current()?,
            Intent::Disable | Intent::Remove => return Ok(None),
        };
        let release = store.source(game).release(version, installed)?;
        if old.selected(game).is_some() && old.version.as_deref() == Some(version) {
            exact(release.artifacts(), &old.slots)?;
        }
        Ok(Some(release))
    }
}

fn check_slots(game: Game, slots: &BTreeMap<Slot, Ownership>) -> Result<()> {
    if !slots.contains_key(&Slot::D3d12) || !slots.contains_key(&Slot::Compiler)
        || game.spec().schema_required && !slots.contains_key(&Slot::Schema) {
        return Err(Error::Record);
    }
    for (slot, item) in slots {
        if !game.slots().contains(slot) || !files::valid_digest(&item.digest)
            || item.borrowed && !matches!(slot, Slot::Schema | Slot::Compiler)
            || item.original.as_ref().is_some_and(|hash| *slot != Slot::Compiler || item.borrowed || !files::valid_digest(hash)) {
            return Err(Error::Record);
        }
    }
    Ok(())
}

pub(crate) fn exact(artifacts: &[crate::Artifact], slots: &BTreeMap<Slot, Ownership>) -> Result<()> {
    if artifacts.len() != slots.len() || artifacts.iter().any(|entry| {
        slots.get(&entry.slot).is_none_or(|owned| owned.digest != entry.sha256)
    }) {
        return Err(Error::Release("signed layout differs from receipt"));
    }
    Ok(())
}

/// Before and after a ready game-local operation, including unchanged support files.
#[derive(Clone, Debug, Serialize)]
pub struct DeploymentPreview {
    /// Observed bytes and current receipt.
    pub before: FileInventory,
    /// Expected bytes and receipt after success.
    pub after: FileInventory,
}

/// Occupied local slots and restoration obligations. Absent keys mean absent files.
#[derive(Clone, Debug, Serialize)]
pub struct FileInventory {
    /// Selected layout, absent before installation or after removal.
    pub layout: Option<RuntimeLayout>,
    /// Exact runtime version.
    pub release: Option<String>,
    /// Active development identity. Mutually exclusive with a signed release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub development: Option<crate::DevelopmentId>,
    /// Fixed destination basenames mapped to SHA-256 digests.
    pub files: BTreeMap<&'static str, String>,
    /// Pre-existing support files excluded from ownership.
    pub borrowed: Vec<&'static str>,
    /// Original compiler digest retained for removal.
    pub original_compiler: Option<String>,
}

impl FileInventory {
    fn new(game: Game, receipt: &Receipt, files: BTreeMap<&'static str, String>) -> Self {
        Self {
            layout: receipt.selected(game),
            release: receipt.version.clone(), development: receipt.development.clone(),
            files,
            borrowed: receipt.slots.iter().filter(|(_, o)| o.borrowed).map(|(slot, _)| slot.name()).collect(),
            original_compiler: receipt.slots.get(&Slot::Compiler).and_then(|o| o.original.clone()),
        }
    }
}

impl DeploymentPreview {
    pub(crate) fn new(game: Game, old: &Receipt, next: &Receipt, seen: &Observation, changes: &[Change]) -> Self {
        let before = FileInventory::new(game, old, seen.inventory());
        let mut files = before.files.clone();
        for change in changes {
            match &change.after {
                Some(hash) => { files.insert(change.slot.name(), hash.clone()); }
                None => { files.remove(change.slot.name()); }
            }
        }
        Self { before, after: FileInventory::new(game, next, files) }
    }
}

impl FileInventory {
    /// Active game-local selection. A registration alone has no origin.
    pub fn origin(&self) -> Option<crate::RuntimeOrigin> {
        self.layout?;
        crate::RuntimeOrigin::from_parts(&self.release, &self.development)
    }
}
