// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::Artifact;

fn fixture(game: Game) -> Release {
    let slots = game.slots().iter().copied().filter(|s| game.runtime_slot(*s));
    let artifacts = slots.map(|slot| Artifact {
        slot, name: slot.name().into(), destination: slot.name().into(), size: Some(1),
        sha256: files::hash(slot.name().as_bytes()), url: String::new(),
    }).collect();
    Release { layout: Some(crate::RuntimeLayout::Standalone), sequence: 1, version: "1".into(), artifacts }
}

#[test]
fn compiler_restored_and_activation_removed_first() {
    for game in [Game::Wuwa, Game::Zzz] {
        let release = fixture(game);
        let mut seen = Observation::default();
        let original = files::hash(b"original game compiler");
        seen.files.insert(Slot::Compiler, original.clone());
        let intent = Intent::Ensure { release: "1".into() };
        let install = build(game, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen).unwrap();
        assert_eq!(install.steps[0].action, Action::Preserve);
        assert!(install.ready());
        let mut seen = Observation::default();
        for change in &install.changes {
            seen.files.insert(change.slot, change.after.clone().unwrap());
        }
        let remove = build(game, "id", Intent::Remove, &install.next, None, seen).unwrap();
        let first = Slot::D3d12;
        assert_eq!(remove.changes[0].slot, first);
        assert_eq!(remove.changes.last().unwrap().after, Some(original));
        assert!(remove.next.slots.is_empty());
    }
}

#[test]
fn a_new_build_can_retire_optional_files() {
    let mut release = fixture(Game::Zzz);
    let intent = Intent::Ensure { release: "1".into() };
    let plan = build(Game::Zzz, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), Observation::default()).unwrap();
    let mut seen = Observation::default();
    for change in &plan.changes {
        seen.files.insert(change.slot, change.after.clone().unwrap());
    }
    release.artifacts.retain(|a| !matches!(a.slot, Slot::Schema));
    let plan = build(Game::Zzz, "id", Intent::Repair, &plan.next, Some(Payload::Signed(&release)), seen).unwrap();
    assert_eq!(plan.changes.iter().map(|c| c.slot).collect::<Vec<_>>(), [Slot::Schema]);
}

#[test]
fn an_existing_proxy_blocks_a_new_placement_where_the_game_or_the_runtime_cannot_take_it() {
    for game in [Game::Wuwa, Game::Zzz] {
        let release = fixture(game);
        for (conflict, ready) in [("dxgi.dll", !game.refuses_dxgi()), ("d3d11.dll", false)] {
            let mut seen = Observation::default();
            if conflict == "dxgi.dll" {
                seen.files.insert(Slot::Dxgi, files::hash(b"unknown proxy"));
            } else {
                seen.conflicts.push(conflict);
            }
            let intent = Intent::Ensure { release: "1".into() };
            let plan = build(game, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen).unwrap();
            assert_eq!(plan.ready(), ready, "{game:?} {conflict}");
            assert!(plan.changes.iter().all(|change| change.slot != Slot::Dxgi));
        }
    }
}

#[test]
fn matching_modules_never_silently_adopt_a_manual_installation() {
    for game in [Game::Wuwa, Game::Zzz] {
        let release = fixture(game);
        for partial in [true, false] {
            let mut seen = Observation::default();
            for entry in &release.artifacts {
                if !partial || entry.slot == Slot::D3d12 {
                    seen.files.insert(entry.slot, entry.sha256.clone());
                }
            }
            let intent = Intent::Ensure { release: "1".into() };
            let plan = build(game, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen).unwrap();
            assert!(!plan.ready());
            assert!(plan.steps.iter().any(|s| s.reason == Some("external_activation")));
        }
    }
}

#[test]
fn removing_leaves_an_updated_borrowed_compiler_in_place() {
    let release = fixture(Game::Zzz);
    let intent = Intent::Ensure { release: "1".into() };
    let mut seen = Observation::default();
    seen.files.insert(Slot::Compiler, release.artifact(Slot::Compiler).unwrap().sha256.clone());
    let install = build(Game::Zzz, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen).unwrap();
    let mut seen = Observation::default();
    seen.files.insert(Slot::Compiler, files::hash(b"patched"));
    seen.files.insert(Slot::D3d12, release.artifact(Slot::D3d12).unwrap().sha256.clone());
    let plan = build(Game::Zzz, "id", Intent::Remove, &install.next, None, seen).unwrap();
    assert!(plan.ready());
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].slot, Slot::D3d12);
    assert!(plan.next.slots.is_empty());
}

#[test]
fn another_tools_startup_module_is_neither_claimed_nor_in_the_way() {
    let release = fixture(Game::Wuwa);
    let intent = Intent::Ensure { release: "1".into() };
    let mut seen = Observation::default();
    seen.files.insert(Slot::Startup, files::hash(b"foreign"));
    let plan = build(Game::Wuwa, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen).unwrap();
    assert!(plan.ready());
    assert!(!plan.next.slots.contains_key(&Slot::Startup));
    assert!(plan.changes.iter().all(|c| c.slot != Slot::Startup));
}

#[test]
fn a_matching_hash_does_not_override_an_inconsistent_signed_length() {
    let release = fixture(Game::Zzz);
    let mut seen = Observation::default();
    seen.files.insert(Slot::Schema, release.artifact(Slot::Schema).unwrap().sha256.clone());
    seen.sizes.insert(Slot::Schema, 100);
    let intent = Intent::Ensure { release: "1".into() };
    let result = build(Game::Zzz, "id", intent, &Receipt::default(), Some(Payload::Signed(&release)), seen);
    assert!(matches!(result, Err(crate::Error::Release(_))));
}
