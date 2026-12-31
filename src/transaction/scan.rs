// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only inventory and conflict checks for game-local transactions.

use std::io;

use cap_std::fs::Dir;

use crate::catalog::Slot;
use crate::plan::Observation;
use crate::{Error, Game, Result, files};

/// A proxy no layout of the runtime starts beside. Any other tool's file loads by itself or after the runtime.
const PROXY: &str = "d3d11.dll";

pub(super) enum Scan {
    Passive,
    Active,
}

impl Scan {
    pub(super) fn active(game: Game) -> Self {
        if game.is_example() { Self::Passive } else { Self::Active }
    }

    pub(super) fn for_plan(record: &crate::store::Record, intent: &crate::Intent) -> Self {
        if *intent == crate::Intent::Remove { Self::Passive } else { Self::active(record.target.game) }
    }
}

pub(super) fn observe(dir: &Dir, game: Game, scan: Scan) -> Result<Observation> {
    scan_directory(dir, game)?;
    let mut seen = Observation::default();
    for &slot in game.slots().iter().chain(game.spec().tool_slots) {
        if let Some((digest, size)) = files::content(dir, slot.name())? {
            seen.sizes.insert(slot, size);
            seen.files.insert(slot, digest);
        }
    }
    if matches!(scan, Scan::Active) {
        match dir.symlink_metadata(PROXY) {
            Ok(_) => seen.conflicts.push(PROXY),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(seen)
}

/// Refuse a name that is one of ours only once Windows has normalized it. A `dxgi.dll` the game takes is no file of ours.
pub(super) fn scan_directory(dir: &Dir, game: Game) -> Result<()> {
    for entry in dir.entries()? {
        let os = entry?.file_name();
        let Some(name) = os.to_str() else { continue };
        let normalized = name.trim_end_matches([' ', '.']);
        let ours = |slot: &&Slot| **slot != Slot::Dxgi || game.refuses_dxgi();
        let mut reserved = game.slots().iter().filter(ours).map(|s| s.name());
        if reserved.any(|slot| name != slot && normalized.eq_ignore_ascii_case(slot)) {
            return Err(Error::UnsafePath(name.into()));
        }
    }
    Ok(())
}
