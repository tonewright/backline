// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;

use crate::{Deployment, Environment, Placement, Snapshot, Target};

use super::*;

fn target(root: &std::path::Path) -> Installation {
    let store = Deployment::open(root.join("state")).unwrap();
    let game = root.join("game");
    let library = root.join("mods");
    fs::create_dir(&game).unwrap();
    fs::create_dir(&library).unwrap();
    fs::write(game.join("Backline-Example.exe"), "starter").unwrap();
    store.register(Target {
        game: Game::Example, root: game, library, placement: Placement::GameLocal,
        environment: Environment::Windows,
    }).unwrap()
}

#[test]
fn interrupted_commit_keeps_a_foreign_edit_and_recovers_twice() {
    let root = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.read().unwrap();
    let install = target(root.path());
    let objects = install.store.objects();
    let mut record = install.record().unwrap();
    let before = files::hash(b"former");
    files::cache(&objects, &b"former"[..], &before, None).unwrap();
    let slot = record.target.root.join(Slot::Example.name());
    record.pending = Some(Journal {
        approval: None,
        token: files::token().unwrap(),
        started: 1,
        changes: vec![Change {
            slot: Slot::Example, before: Some(before), after: Some(files::hash(b"new")),
        }],
    });
    install.save(&record).unwrap();
    fs::write(&slot, "foreign").unwrap();
    let reopened = Deployment::open(root.path().join("state")).unwrap().target(install.id()).unwrap();
    let legacy = reopened.pending_deployment().unwrap().unwrap();
    assert!(legacy.target.is_none() && legacy.revision.is_none());
    assert!(matches!(reopened.recover_revision(&"a".repeat(64)), Err(Error::Stale)));
    assert!(matches!(reopened.plan(Intent::Remove), Err(Error::RecoveryRequired)));
    assert!(reopened.recover().is_err());
    assert_eq!(fs::read(&slot).unwrap(), b"foreign");
    assert!(reopened.status(&Snapshot::capture()).unwrap().recovery_required);
    fs::write(&slot, "new").unwrap();
    fs::remove_dir(&record.target.library).unwrap();
    reopened.recover().unwrap();
    reopened.recover().unwrap();
    assert_eq!(fs::read(&slot).unwrap(), b"former");
    assert!(!reopened.status(&Snapshot::capture()).unwrap().recovery_required);
}

#[test]
fn unwritten_slots_are_never_undone() {
    let root = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.read().unwrap();
    let install = target(root.path());
    let mut record = install.record().unwrap();
    let slot = record.target.root.join(Slot::Example.name());
    record.pending = Some(Journal {
        approval: None,
        token: files::token().unwrap(),
        started: 0,
        changes: vec![Change {
            slot: Slot::Example, before: None, after: Some(files::hash(b"new")),
        }],
    });
    install.save(&record).unwrap();
    fs::write(&slot, "new").unwrap();
    install.recover().unwrap();
    assert_eq!(fs::read(slot).unwrap(), b"new");
}

#[test]
fn overlapping_operations_return_busy() {
    let root = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.read().unwrap();
    let install = target(root.path());
    let _hold = install.store.lock().unwrap();
    assert!(matches!(install.plan(Intent::Remove), Err(Error::Busy)));
}

#[test]
fn both_real_layouts_reject_case_aliases() {
    let root = tempfile::tempdir().unwrap();
    let dir = files::directory(root.path()).unwrap();
    for name in ["DxGi.dll", "D3D12.DLL", "Overtone-Chain", "D3D11.dll", "Dxgi.ReShade.dll", "D3D12.ReShade.DLL"] {
        fs::write(root.path().join(name), "foreign").unwrap();
        for game in [Game::Wuwa, Game::Zzz] {
            assert!(scan_directory(&dir, game, false).is_err());
        }
        fs::remove_file(root.path().join(name)).unwrap();
    }
}

#[test]
fn multi_file_failure_restores_the_original_compiler() {
    let root = tempfile::tempdir().unwrap();
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.read().unwrap();
    let install = target(root.path());
    let mut record = install.record().unwrap();
    let game = record.target.root.clone();
    let mut install = install;
    install.game = Game::Wuwa;
    record.target.game = Game::Wuwa;
    let dir = files::directory(&game).unwrap();
    let compiler = game.join(Slot::Compiler.name());
    fs::write(&compiler, "original").unwrap();
    let planned = files::hash(b"new");
    let objects = install.store.objects();
    files::cache(&objects, &b"new"[..], &planned, None).unwrap();
    let release = crate::Release {
        layout: None, sequence: 1, version: "fixture".into(),
        artifacts: [Slot::Compiler, Slot::D3d12, Slot::Dxgi].map(|slot| crate::Artifact {
            name: slot.name().into(), destination: slot.name().into(), slot, sha256: planned.clone(),
            url: String::new(), size: Some(3),
        }).to_vec(),
    };
    let intent = Intent::Ensure { release: "fixture".into() };
    let seen = observe(&dir, Game::Wuwa, Scan::Active).unwrap();
    let plan = plan::build(Game::Wuwa, install.id(), intent, &record.current, Some(&release), seen).unwrap();
    let cancelled = install.execute(&mut record, Some(&dir), plan.clone(), |file| file.completed == 0);
    assert!(matches!(cancelled, Err(Error::Cancelled)));
    assert_eq!(fs::read(&compiler).unwrap(), b"original");
    assert!(record.pending.is_none());
    // Simulate a conflicting file appearing after approval, before its turn.
    fs::write(game.join("dxgi.dll"), "other").unwrap();
    assert!(matches!(install.execute(&mut record, Some(&dir), plan, |_| true), Err(Error::Stale)));
    assert_eq!(fs::read(compiler).unwrap(), b"original");
    assert_eq!(fs::read(game.join("dxgi.dll")).unwrap(), b"other");
    assert!(!game.join("d3d12.dll").exists());
    assert!(install.record().unwrap().pending.is_none());
}

#[test]
fn loose_chains_block_even_with_unoccupied_runtime_slots() {
    let root = tempfile::tempdir().unwrap();
    let dir = files::directory(root.path()).unwrap();
    for name in ["dxgi.reshade.dll", "d3d12.reshade.dll"] {
        fs::write(root.path().join(name), "loose").unwrap();
        let seen = observe(&dir, Game::Wuwa, Scan::Active).unwrap();
        assert_eq!(seen.conflicts, [name]);
        assert!(observe(&dir, Game::Wuwa, Scan::Passive).unwrap().conflicts.is_empty());
        fs::remove_file(root.path().join(name)).unwrap();
    }
}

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

#[test]
fn independent_provider_must_restore_all_supported_slots() {
    let scratch = tempfile::tempdir().unwrap();
    let dir = files::directory(scratch.path()).unwrap();
    let owner = String::from("provider");
    let delegate = Intent::Delegate { owner: owner.clone() };
    let game = Game::Wuwa;
    let receipt = crate::plan::Receipt::default();
    let seen = observe(&dir, game, Scan::Active).unwrap();
    let external = plan::build(game, "id", delegate, &receipt, None, seen).unwrap().next;
    let reclaim = Intent::Reclaim { owner };
    fs::write(scratch.path().join("winmm.dll"), "other").unwrap();
    let mut seen = observe(&dir, game, Scan::Active).unwrap();
    crate::addons::inspect(&dir, &mut seen, &reclaim, &external).unwrap();
    assert!(matches!(plan::build(game, "id", reclaim, &external, None, seen), Err(Error::Blocked)));
}
