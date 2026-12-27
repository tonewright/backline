// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only inventory and conflict checks for game-local transactions.

use std::io;

use cap_std::fs::Dir;

use crate::plan::Observation;
use crate::{Error, Game, Result, files};

fn chain_names() -> impl Iterator<Item = &'static str> {
    std::iter::once("d3d11.dll").chain(crate::chain::NAMES)
}

pub(super) enum Scan {
    Passive,
    Active,
    Graphics,
}

impl Scan {
    pub(super) fn active(game: Game) -> Self {
        if game.spec().extended_graphics { Self::Graphics } else { Self::Active }
    }

    pub(super) fn for_plan(record: &crate::store::Record, intent: &crate::Intent) -> Self {
        let game = record.target.game;
        if *intent == crate::Intent::Remove && (!game.spec().extended_graphics || record.current.version.is_none()) {
            Self::Passive
        } else {
            Self::active(game)
        }
    }
}

pub(super) fn observe(dir: &Dir, game: Game, scan: Scan) -> Result<Observation> {
    let conflicts = scan_directory(dir, game, matches!(scan, Scan::Graphics))?;
    let mut seen = Observation { conflicts, ..Observation::default() };
    for &slot in game.slots().iter().chain(game.spec().tool_slots) {
        if let Some((digest, size)) = files::content(dir, slot.name())? {
            seen.sizes.insert(slot, size);
            seen.files.insert(slot, digest);
        }
    }
    if !game.is_example() && matches!(scan, Scan::Active) {
        // Unreviewed legacy chains can activate extra code even when both slots are free.
        for name in chain_names() {
            match dir.symlink_metadata(name) {
                Ok(_) if name == crate::chain::ROOT && crate::chain::inactive(dir)? => {}
                Ok(_) => seen.conflicts.push(name),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(seen)
}

pub(super) fn scan_directory(dir: &Dir, game: Game, graphics: bool) -> Result<Vec<&'static str>> {
    let mut conflicts = Vec::new();
    for entry in dir.entries()? {
        let os = entry?.file_name();
        let Some(name) = os.to_str() else { continue };
        let normalized = name.trim_end_matches([' ', '.']);
        let mut reserved = game.slots().iter().chain(crate::catalog::TOOL_SLOTS).map(|s| s.name()).chain(chain_names());
        if reserved.any(|slot| name != slot && normalized.eq_ignore_ascii_case(slot)) {
            return Err(Error::UnsafePath(name.into()));
        }
        if graphics && let Some(slot) = crate::graphics::occupant(dir, name)?
            && !game.slots().iter().any(|s| s.name() == slot) {
            conflicts.push(slot);
        }
    }
    conflicts.sort_unstable();
    conflicts.dedup();
    Ok(conflicts)
}
