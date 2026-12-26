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
    Release { layout: None, sequence: 1, version: "1".into(), artifacts }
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
            let plan = build(game, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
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
    let install = build(Game::Zzz, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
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
fn an_occupied_optional_slot_is_never_claimed_or_retired() {
    let release = fixture(Game::Wuwa);
    let intent = Intent::Ensure { release: "1".into() };
    let mut seen = Observation::default();
    seen.files.insert(Slot::Startup, files::hash(b"foreign"));
    let plan = build(Game::Wuwa, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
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
    let result = build(Game::Zzz, "id", intent, &Receipt::default(), Some(&release), seen);
    assert!(matches!(result, Err(crate::Error::Release(_))));
}

#[test]
fn matching_compiler_is_borrowed_until_a_kept_original_is_available() {
    let release = fixture(Game::Wuwa);
    let intent = Intent::Migrate { release: "1".into(), addons: Vec::new() };
    let compiler = release.artifact(Slot::Compiler).unwrap().sha256.clone();
    for backup in [None, Some(files::hash(b"game compiler"))] {
        let mut seen = Observation { compiler_backup: backup.clone(), ..Observation::default() };
        seen.files.insert(Slot::Compiler, compiler.clone());
        let plan = build(Game::Wuwa, "id", intent.clone(), &Receipt::default(), Some(&release), seen).unwrap();
        let entry = &plan.next.slots[&Slot::Compiler];
        assert_eq!(entry.borrowed, backup.is_none());
        assert_eq!(entry.original, backup);
    }
}

#[test]
fn removing_a_parked_tool_never_erases_a_conflict_or_deletes_a_missing_proxy() {
    let release = fixture(Game::Wuwa);
    let addon = crate::Addon {
        tool: crate::Tool::Reshade, proxy: crate::Proxy::Dxgi, sha256: files::hash(b"ReShade"),
    };
    let mut seen = Observation::default();
    seen.files.insert(Slot::Dxgi, addon.sha256.clone());
    let intent = Intent::Migrate { release: "1".into(), addons: vec![addon] };
    let initial = build(Game::Wuwa, "id", intent, &Receipt::default(), Some(&release), seen).unwrap();
    let mut old = initial.next;
    let item = old.addons.get_mut(&Slot::Dxgi).unwrap();
    item.enabled = false;
    let hash = item.addon.sha256.clone();
    for changed in [false, true] {
        let mut seen = Observation::default();
        seen.files.insert(Slot::DisabledDxgi, hash.clone());
        if changed {
            seen.files.insert(Slot::Dxgi, files::hash(b"foreign"));
        }
        let plan = build(Game::Wuwa, "id", Intent::Remove, &old, None, seen).unwrap();
        assert_ne!(plan.ready(), changed);
        assert!(plan.changes.iter().all(|c| c.slot != Slot::Dxgi && c.slot != Slot::DisabledDxgi));
    }
}
