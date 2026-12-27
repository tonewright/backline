// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::{Value, json};

use super::*;
use crate::DirectoryState;

fn dir(f: &Fixture) -> PathBuf {
    f.temp.path().join(if cfg!(windows) { "Overtone" } else { "overtone" }).join("handoffs")
}

fn custody(f: &Fixture) -> PathBuf {
    dir(f).join(format!("{}.json", &f.install.id()[..64]))
}

fn document(f: &Fixture, state: &str) -> Value {
    json!({"format":1, "identity": f.install.record().unwrap().identity, "to":"backline",
        "state":state, "after":{"dxcompiler.dll":files::hash(b"original")}, "future_field":true})
}

fn publish(f: &Fixture, value: &Value) {
    fs::write(custody(f), value.to_string()).unwrap();
}

fn install() -> Intent {
    Intent::Install { release: "1".into(), layout: Proxy }
}

fn adopt() -> Intent {
    Intent::Migrate { release: "1".into(), addons: vec![] }
}

#[test]
fn custody_capability_matches_registration_and_plan_review() {
    assert!(!Game::Example.uses_overtone_custody());
    for (game, required) in [(Game::Wuwa, true), (Game::Zzz, false)] {
        assert_eq!(game.uses_overtone_custody(), required);
        let f = Fixture::new(game);
        f.stage(Standalone, "1");
        let target = f.install.record().unwrap().target;
        fs::create_dir_all(dir(&f)).unwrap();
        publish(&f, &document(&f, "releasing"));
        let registration = f.install.store.review_registration(&target);
        let plan = f.install.plan(Intent::Install { layout: Standalone, release: "1".into() });
        if required {
            assert!(matches!(registration, Err(Error::HandoffUnfinished)));
            assert!(matches!(plan, Err(Error::HandoffUnfinished)));
        } else {
            registration.unwrap();
            assert!(plan.unwrap().ready());
        }
    }
}

#[test]
fn ambiguous_records_and_transitional_states_block_every_writer() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    let target = f.install.record().unwrap().target;
    let valid = document(&f, "released");
    let file = custody(&f);
    for (field, bad) in [
        ("format", json!(2)), ("identity", json!([1, 2])), ("to", json!("other")), ("state", json!("taken")),
        ("after", json!({"../foreign": "00".repeat(32)})), ("state", json!({"released":null})),
        ("after", json!({"dxgi.dll": "broken"})),
    ] {
        let mut changed = valid.clone();
        changed[field] = bad;
        publish(&f, &changed);
        assert!(matches!(f.install.plan(install()), Err(Error::OwnershipUnknown)));
    }
    let array = json!([1,valid["identity"],"backline","released",valid["after"]]);
    let duplicate = valid.to_string().replace("\"after\":{", &format!("\"after\":{{\"dxcompiler.dll\":\"{}\",", "00".repeat(32)));
    for bytes in ["{".into(), array.to_string(), duplicate] {
        fs::write(&file, bytes).unwrap();
        assert!(matches!(f.install.plan(install()), Err(Error::OwnershipUnknown)));
    }
    for phase in ["releasing", "returning"] {
        let record = document(&f, phase);
        publish(&f, &record);
        for intent in [install(), adopt(), Intent::Reclaim { owner: "overtone".into() }, Intent::Remove] {
            assert!(matches!(f.install.plan(intent), Err(Error::HandoffUnfinished)));
        }
        assert!(matches!(f.install.store.register(target.clone()), Err(Error::HandoffUnfinished)));
        assert!(matches!(f.install.prepare_current("1"), Err(Error::HandoffUnfinished)));
        assert!(matches!(f.install.prepare_start("1", ""), Err(Error::HandoffUnfinished)));
        assert!(matches!(f.install.configure(crate::Edit::Console, ""), Err(Error::HandoffUnfinished)));
        assert!(matches!(f.install.unregister(), Err(Error::HandoffUnfinished)));
        assert!(matches!(f.install.recover(), Err(Error::HandoffUnfinished)));
        assert_eq!(fs::read_to_string(&file).unwrap(), record.to_string());
    }
    publish(&f, &document(&f, "returned"));
    assert!(matches!(f.install.plan(install()), Err(Error::OwnedElsewhere)));
    assert_eq!(f.inventory(), initial);
}

#[test]
fn release_binds_approval_but_the_baseline_is_consumed_once() {
    let f = Fixture::new(Game::Wuwa);
    f.stage(Proxy, "1");
    let clean = f.install.plan(install()).unwrap();
    let mut record = document(&f, "released");
    publish(&f, &record);
    assert!(matches!(clean.apply(&f.install), Err(Error::Stale)));
    let plan = f.install.plan(install()).unwrap();
    record["revision"] = json!("next approval");
    publish(&f, &record);
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    let plan = f.install.plan(install()).unwrap();
    fs::write(f.bin.join("dxcompiler.dll"), b"patch").unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::InventoryChanged)));
    fs::write(f.bin.join("dxcompiler.dll"), b"original").unwrap();
    plan.apply(&f.install).unwrap();
    fs::remove_file(custody(&f)).unwrap();
    assert!(matches!(f.install.plan(Intent::Remove), Err(Error::OwnershipUnknown)));
    publish(&f, &record);
    f.stage(Standalone, "1");
    f.commit(MIGRATE);
    f.check(Standalone, "1");
    f.commit(Intent::RollbackLayout);
    f.commit(Intent::Remove);
    assert_eq!(fs::read_to_string(custody(&f)).unwrap(), record.to_string());
}

#[test]
fn exact_adoption_needs_release_and_matching_retained_compiler() {
    let f = Fixture::new(Game::Wuwa);
    f.stage(Proxy, "1");
    let mut release = document(&f, "released");
    for name in [SCHEMA, "dxgi.dll", "version.dll", "d3d12.dll", "dxcompiler.dll"] {
        let source = match name {
            "dxgi.dll" => DXGI,
            "version.dll" => START,
            "d3d12.dll" => STUB,
            other => other,
        };
        let bytes = fs::read(f.temp.path().join(source)).unwrap();
        fs::write(f.bin.join(name), &bytes).unwrap();
        release["after"][name] = json!(files::hash(&bytes));
    }
    let name = "overtone-chain/kept/game/dxcompiler.dll";
    let backup = f.bin.join(name);
    fs::create_dir_all(backup.parent().unwrap()).unwrap();
    release["after"][name] = json!(files::hash(b"original"));
    assert!(matches!(f.install.plan(adopt()), Err(Error::HandoffRequired)));
    publish(&f, &release);
    assert!(matches!(f.install.plan(adopt()), Err(Error::InventoryChanged)));
    fs::write(&backup, b"wrong").unwrap();
    assert!(matches!(f.install.plan(adopt()), Err(Error::InventoryChanged)));
    fs::write(&backup, b"original").unwrap();
    f.commit(adopt());
    f.commit(Intent::Remove);
    assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
    assert_eq!(fs::read(backup).unwrap(), b"original");
    assert!(f.bin.join(SCHEMA).exists());
}

#[test]
fn delegated_reclaim_requires_the_exact_release_and_original_baseline() {
    let f = Fixture::new(Game::Wuwa);
    let owner = String::from("overtone");
    f.commit(Intent::Delegate { owner: owner.clone() });
    let reclaim = Intent::Reclaim { owner };
    assert!(matches!(f.install.plan(reclaim.clone()), Err(Error::HandoffRequired)));
    publish(&f, &document(&f, "returning"));
    assert!(matches!(f.install.plan(reclaim.clone()), Err(Error::HandoffUnfinished)));
    publish(&f, &document(&f, "released"));
    f.commit(reclaim);
    assert!(f.status().external_owner.is_none());
}

fn replace(f: &Fixture) -> PathBuf {
    let moved = f.bin.with_file_name("previous");
    fs::rename(&f.bin, &moved).unwrap();
    fs::create_dir(&f.bin).unwrap();
    fs::write(f.bin.join(Game::Wuwa.images()[1]), b"new client").unwrap();
    fs::write(f.bin.join("dxgi.dll"), b"foreign").unwrap();
    moved
}

#[test]
fn quarantine_keeps_every_reference_and_requires_a_new_registration_review() {
    let f = proxy();
    f.commit(MIGRATE);
    let original = f.inventory();
    let target = f.install.record().unwrap().target;
    #[cfg(unix)]
    {
        let mut shared = target.clone();
        shared.environment = prefix(f.temp.path(), "other");
        f.install.attach(shared).unwrap();
    }
    let store = &f.install.store;
    let moved = replace(&f);
    let replacement = f.inventory();
    let plan = f.install.retirement().unwrap();
    assert_eq!(plan.state, DirectoryState::Replaced);
    assert_eq!(plan.files.len(), 3);
    assert_eq!(plan.rollback.len(), 5);
    assert_eq!(plan.originals["dxcompiler.dll"], files::hash(b"original"));
    assert_eq!(plan.bindings.len(), if cfg!(unix) { 2 } else { 1 });
    assert!(plan.ready);
    assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
    assert!(matches!(f.install.retire("wrong"), Err(Error::Stale)));
    assert!(f.install.unregister().is_err());
    let saved = f.cached(b"original");
    fs::write(&saved, b"damaged").unwrap();
    assert!(!f.install.retirement().unwrap().ready);
    assert!(matches!(f.install.retire(&plan.revision), Err(Error::Stale)));
    fs::write(saved, b"original").unwrap();
    let hold = store.base.join("wuwa-start.json");
    fs::write(&hold, r#"{"state":"sent","target":"busy","session":"pending","seen":false}"#).unwrap();
    assert!(!f.install.retirement().unwrap().ready);
    assert!(f.install.retire(&plan.revision).is_err());
    fs::remove_file(hold).unwrap();
    let alternate = f.bin.with_file_name("replacement");
    fs::rename(&f.bin, &alternate).unwrap();
    assert_eq!(f.install.retirement().unwrap().state, DirectoryState::Missing);
    fs::rename(&moved, &f.bin).unwrap();
    assert!(matches!(f.install.retire(&plan.revision), Err(Error::Stale)));
    fs::rename(&f.bin, &moved).unwrap();
    fs::rename(&alternate, &f.bin).unwrap();
    f.install.retire(&plan.revision).unwrap();
    let reopened = Deployment::isolated(f.temp.path()).unwrap().target(f.install.id()).unwrap();
    reopened.retire(&plan.revision).unwrap();
    assert!(matches!(reopened.plan(Intent::Remove), Err(Error::Quarantined)));
    assert!(store.eviction(f.game, "1").unwrap().objects.is_empty());
    assert_eq!(f.inventory(), replacement);
    assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
    let review = store.review_registration(&target).unwrap();
    assert_eq!(review.prior_bindings, plan.bindings);
    fs::rename(&f.bin, &alternate).unwrap();
    fs::rename(&moved, &f.bin).unwrap();
    assert!(matches!(store.register(target.clone()), Err(Error::Quarantined)));
    assert!(store.register_reviewed(target.clone(), &review.revision).is_err());
    assert_eq!(f.inventory(), original);
    let restore = reopened.retirement().unwrap();
    assert!(restore.can_reactivate);
    reopened.reactivate(&restore.revision).unwrap();
    f.check(Standalone, "1");
    fs::rename(&f.bin, &moved).unwrap();
    fs::rename(&alternate, &f.bin).unwrap();
    let plan = f.install.retirement().unwrap();
    f.install.retire(&plan.revision).unwrap();
    let review = store.review_registration(&target).unwrap();
    let fresh = store.register_reviewed(target, &review.revision).unwrap();
    assert_ne!(fresh.id(), f.install.id());
    assert_eq!(fresh.inspect().unwrap().layout, None);
    assert_eq!(f.inventory(), replacement);
}

#[test]
fn returned_empty_registration_can_be_retired_and_moving_the_replacement_does_not_skip_review() {
    let f = Fixture::new(Game::Wuwa);
    let mut target = f.install.record().unwrap().target;
    publish(&f, &document(&f, "returned"));
    replace(&f);
    let review = f.install.retirement().unwrap();
    f.install.retire(&review.revision).unwrap();
    let moved = target.root.with_file_name("new-root");
    fs::rename(&target.root, &moved).unwrap();
    target.root = moved;
    assert!(matches!(f.install.store.register(target), Err(Error::Replacement)));
}

#[test]
fn journal_publication_failure_leaves_the_original_registration_and_bytes_intact() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage(Proxy, "1");
    let plan = f.install.plan(install()).unwrap();
    let state = f.install.store.base.join(format!("{}.json", &f.install.id()[..64]));
    let blocked = state.with_extension("prior");
    let result = f.install.apply_with_progress(install(), &plan.revision, |p| {
        if p.completed == 0 {
            fs::rename(&state, &blocked).unwrap();
            fs::create_dir(&state).unwrap();
        }
        true
    });
    fs::remove_dir(&state).unwrap();
    fs::rename(&blocked, state).unwrap();
    assert!(result.is_err());
    assert_eq!(f.inventory(), initial);
    assert!(f.status().release.is_none());
}

#[test]
fn changed_custody_cannot_recover_a_different_interrupted_claim() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage(Proxy, "1");
    let handoff = document(&f, "released");
    publish(&f, &handoff);
    let plan = f.install.plan(install()).unwrap();
    let stop = std::panic::catch_unwind(|| f.install.apply_with_progress(install(), &plan.revision, |p| {
        assert_eq!(p.completed, 0, "fixture interruption");
        true
    }));
    assert!(stop.is_err());
    let pending = f.install.pending_deployment().unwrap().unwrap();
    assert_eq!(pending.revision, Some(plan.revision.clone()));
    assert_eq!(pending.directory_identity, f.install.record().unwrap().identity);
    assert_eq!(pending.target.as_deref(), Some(f.install.id()));
    assert!(matches!(f.install.recover_revision("wrong"), Err(Error::Stale)));
    let mut newer = handoff.clone();
    newer["revision"] = json!("another");
    publish(&f, &newer);
    assert!(matches!(f.install.recover(), Err(Error::OwnershipUnknown)));
    publish(&f, &handoff);
    let moved = replace(&f);
    let review = f.install.retirement().unwrap();
    assert!(review.recovery_required && !review.ready);
    assert!(f.install.retire(&review.revision).is_err());
    assert!(f.install.recover_revision(&plan.revision).is_err());
    fs::rename(&f.bin, f.bin.with_file_name("other")).unwrap();
    fs::rename(moved, &f.bin).unwrap();
    f.install.recover_revision(&plan.revision).unwrap();
    assert!(f.install.pending_deployment().unwrap().is_none());
    assert_eq!(f.inventory(), initial);
}

#[cfg(windows)]
#[test]
fn unreadable_custody_is_never_treated_as_absence() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = Fixture::new(Game::Wuwa);
    publish(&f, &document(&f, "released"));
    let _locked = fs::OpenOptions::new().read(true).share_mode(0).open(custody(&f)).unwrap();
    assert!(matches!(f.install.plan(install()), Err(Error::OwnershipUnknown)));
}

#[cfg(unix)]
#[test]
fn links_in_place_of_the_client_directory_are_not_replacements() {
    let f = Fixture::new(Game::Wuwa);
    let moved = f.bin.with_file_name("old");
    fs::rename(&f.bin, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &f.bin).unwrap();
    let review = f.install.retirement().unwrap();
    assert_eq!(review.state, DirectoryState::Inaccessible);
    assert!(!review.ready);
}

#[test]
fn approval_cannot_outlive_a_change_inside_progress() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage(Proxy, "1");
    publish(&f, &document(&f, "released"));
    let plan = f.install.plan(install()).unwrap();
    let result = f.install.apply_with_progress(install(), &plan.revision, |_| {
        fs::write(f.bin.join(SCHEMA), b"changed by another writer").unwrap();
        true
    });
    assert!(matches!(result, Err(Error::InventoryChanged)));
    assert_eq!(fs::read(f.bin.join(SCHEMA)).unwrap(), b"changed by another writer");
    fs::remove_file(f.bin.join(SCHEMA)).unwrap();
    assert_eq!(initial, f.inventory());
    assert!(!f.status().recovery_required);
    let result = f.install.apply_with_progress(install(), &plan.revision, |_| {
        publish(&f, &document(&f, "returning"));
        true
    });
    assert!(matches!(result, Err(Error::Stale)));
    assert_eq!(initial, f.inventory());
    assert!(!f.status().recovery_required);
}
