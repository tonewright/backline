// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::Artifact;

fn fixture(game: Game) -> Release {
    let slots = Slot::all(game).iter().copied().filter(|s| game == Game::Wuwa || *s <= Slot::D3d12);
    let artifacts = slots.map(|slot| Artifact {
        slot, name: slot.name().into(), destination: slot.name().into(), size: Some(1),
        sha256: files::hash(slot.name().as_bytes()), url: String::new(),
    }).collect();
    Release { sequence: 1, version: "1".into(), artifacts }
}

#[test]
fn compiler_restored_and_activation_removed_first() {
    for game in [Game::Wuwa, Game::Zzz] {
        let release = fixture(game);
        let mut seen = Observation::default();
        let original = files::hash(b"original game compiler");
        seen.files.insert(Slot::Compiler, original.clone());
        let intent = Intent::Ensure { release: "1".into() };
        let install = build(game, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
        assert_eq!(install.steps[0].action, Action::Preserve);
        assert!(install.ready());
        let mut seen = Observation::default();
        for change in &install.changes {
            seen.files.insert(change.slot, change.after.clone().unwrap());
        }
        let remove = build(game, "id", Intent::Remove, &install.next, None, seen).unwrap();
        let first = if game == Game::Wuwa { Slot::Startup } else { Slot::D3d12 };
        assert_eq!(remove.changes[0].slot, first);
        assert_eq!(remove.changes.last().unwrap().after, Some(original));
        assert!(remove.next.slots.is_empty());
    }
}

#[test]
fn a_new_build_can_retire_optional_files() {
    let mut release = fixture(Game::Wuwa);
    let intent = Intent::Ensure { release: "1".into() };
    let plan = build(Game::Wuwa, "id", intent, &Receipt::default(), Some(&release), Observation::default()).unwrap();
    let mut seen = Observation::default();
    for change in &plan.changes {
        seen.files.insert(change.slot, change.after.clone().unwrap());
    }
    release.artifacts.retain(|a| !matches!(a.slot, Slot::Schema | Slot::Startup));
    let plan = build(Game::Wuwa, "id", Intent::Repair, &plan.next, Some(&release), seen).unwrap();
    assert_eq!(plan.changes.iter().map(|c| c.slot).collect::<Vec<_>>(), [Slot::Startup, Slot::Schema]);
}

#[test]
fn existing_proxies_and_chains_block_new_placements() {
    for game in [Game::Wuwa, Game::Zzz] {
        let release = fixture(game);
        for conflict in ["dxgi.dll", "overtone-chain", "d3d11.dll"] {
            let mut seen = Observation::default();
            if conflict == "dxgi.dll" {
                seen.files.insert(Slot::Dxgi, files::hash(b"unknown proxy"));
            } else {
                seen.conflicts.push(conflict);
            }
            let intent = Intent::Ensure { release: "1".into() };
            let plan = build(game, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
            assert!(!plan.ready());
        }
    }
}
