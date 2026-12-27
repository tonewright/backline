// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::Cell;
use std::panic::catch_unwind;

use super::*;

thread_local! {
    static STOP: Cell<Option<(usize, &'static str)>> = const { Cell::new(None) };
}

pub(crate) fn checkpoint(index: usize, boundary: &'static str) {
    if STOP.get() == Some((index, boundary)) {
        STOP.set(None);
        panic!("simulated interruption");
    }
}

pub(super) fn interrupt_first_write(f: &Fixture, plan: &crate::Plan) {
    STOP.set(Some((0, "synced")));
    assert!(catch_unwind(|| plan.apply(&f.install)).is_err());
    assert_eq!(STOP.get(), None);
}

pub(super) fn interrupt(f: &Fixture, intent: Intent) {
    let plan = f.install.plan(intent).unwrap();
    let before = f.inventory();
    let receipt = f.install.record().unwrap().current;
    assert!(plan.ready() && !plan.changes.is_empty());
    for (index, change) in plan.changes.iter().enumerate() {
        for boundary in ["marked", "temporary", "synced"] {
            if boundary == "temporary" && change.after.is_none() {
                continue;
            }
            STOP.set(Some((index, boundary)));
            assert!(catch_unwind(|| plan.apply(&f.install)).is_err());
            assert_eq!(STOP.get(), None);
            let store = Deployment::isolated(f.temp.path()).unwrap();
            let reopened = store.target(f.install.id()).unwrap();
            assert!(matches!(plan.apply(&reopened), Err(Error::RecoveryRequired)));
            assert!(f.status().recovery_required);
            let pending = reopened.pending_deployment().unwrap().unwrap();
            assert_eq!(pending.revision.as_ref(), Some(&plan.revision));
            let origins = pending.origins.unwrap();
            let local = plan.local.as_ref().unwrap();
            assert_eq!(origins.before, local.before.origin());
            assert_eq!(origins.after, local.after.origin());
            assert_eq!(origins.before, f.status().origin());
            assert!(matches!(reopened.preflight_external(&["-krqlv=sd".into()]), Err(Error::RecoveryRequired)));
            assert!(matches!(reopened.review_external_play(&["-krqlv=sd".into()]), Err(Error::RecoveryRequired)));
            if boundary == "synced" {
                STOP.set(Some((0, "synced")));
                assert!(catch_unwind(|| reopened.recover()).is_err());
                assert_eq!(STOP.get(), None);
            }
            reopened.recover_revision(&plan.revision).unwrap();
            reopened.recover().unwrap();
            assert_eq!(before, f.inventory());
            assert_eq!(receipt, reopened.record().unwrap().current);
            assert!(!f.status().recovery_required);
        }
    }
    plan.apply(&f.install).unwrap();
}

#[test]
fn reopening_after_every_durable_boundary_restores_the_prior_receipt_and_bytes() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage("1");
    f.stage("2");
    interrupt(&f, Intent::Install { release: "1".into() });
    interrupt(&f, Intent::Ensure { release: "2".into() });
    interrupt(&f, Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn standalone_only_journals_recover_the_approved_install_and_last_removal() {
    let f = Fixture::new(Game::Zzz);
    let initial = f.inventory();
    f.stage("1");
    interrupt(&f, Intent::Install { release: "1".into() });
    interrupt(&f, Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn final_readback_checks_support_and_forbidden_modules_before_committing() {
    for (game, name) in [
        (Game::Wuwa, "dxcompiler.dll"), (Game::Wuwa, "dxgi.dll"),
        (Game::Zzz, "dxcompiler.dll"), (Game::Zzz, "dxgi.dll"),
    ] {
        let f = Fixture::new(game);
        f.fresh();
        f.stage("2");
        let before = f.inventory();
        let update = Intent::Ensure { release: "2".into() };
        let plan = f.install.plan(update.clone()).unwrap();
        let path = f.bin.join(name);
        let result = f.install.apply_with_progress(update, &plan.revision, |progress| {
            if progress.name == "d3d12.dll" {
                fs::write(&path, "foreign").unwrap();
            }
            true
        });
        assert!(matches!(result, Err(Error::Stale)));
        assert_eq!(f.status().release.as_deref(), Some("1"));
        assert_eq!(fs::read(&path).unwrap(), b"foreign");
        if name == "dxgi.dll" {
            fs::remove_file(&path).unwrap();
        } else {
            fs::write(&path, &before[name]).unwrap();
        }
        f.install.recover().unwrap();
        assert_eq!(f.inventory(), before);
    }
}

#[test]
fn malformed_journal_is_refused_before_any_undo() {
    let f = Fixture::new(Game::Zzz);
    let mut record = f.install.record().unwrap();
    let original = f.inventory();
    let hash = files::hash(b"created");
    fs::write(f.bin.join(SCHEMA), b"created").unwrap();
    let pending = f.inventory();
    // Undo runs in reverse. The second entry is valid and must stay untouched.
    let mut journal = serde_json::json!({
        "token": files::token().unwrap(), "started": 2,
        "changes": [
            {"slot": "winmm", "before": null, "after": hash},
            {"slot": "schema", "before": null, "after": hash}
        ],
    });
    for (slot, digest) in [
        ("winmm", hash.as_str()), ("dxgi", &hash), ("startup", &hash), ("d3d12", "invalid"),
    ] {
        journal["changes"][0]["slot"] = slot.into();
        journal["changes"][0]["after"] = digest.into();
        record.pending = Some(serde_json::from_value(journal.clone()).unwrap());
        f.install.save(&record).unwrap();
        assert!(matches!(f.install.recover(), Err(Error::Record)));
        assert_eq!(f.inventory(), pending);
        assert!(f.install.pending_deployment().unwrap().is_some());
    }
    journal["changes"][0]["after"] = hash.into();
    record.pending = Some(serde_json::from_value(journal).unwrap());
    f.install.save(&record).unwrap();
    f.install.recover().unwrap();
    assert_eq!(f.inventory(), original);
}

#[test]
fn observed_proxy_names_do_not_grant_standalone_only_receipts_ownership() {
    use crate::catalog::Slot;

    for explicit in [false, true] {
        let f = Fixture::new(Game::Zzz);
        f.stage("1");
        if explicit {
            f.commit(Intent::Install { release: "1".into() });
        } else {
            f.commit(Intent::Ensure { release: "1".into() });
        }
        let mut record = f.install.record().unwrap();
        let entry = record.current.slots[&Slot::D3d12].clone();
        for slot in [Slot::Dxgi, Slot::Startup, Slot::Winmm, Slot::Example] {
            record.current.slots.insert(slot, entry.clone());
            f.install.save(&record).unwrap();
            let before = f.inventory();
            assert!(matches!(f.install.plan(Intent::Remove), Err(Error::Record)));
            assert_eq!(f.inventory(), before);
            record.current.slots.remove(&slot);
        }
        f.install.save(&record).unwrap();
        f.commit(Intent::Remove);
        assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
    }
}

#[test]
fn older_transfers_and_proxy_receipts_never_authorize_changes_or_recovery() {
    use serde_json::json;

    let f = installed();
    let before = f.inventory();
    let original = f.cached(b"original");
    let store = &f.install.store;
    let path = store.base.join(format!("{}.json", &f.install.id()[..64]));
    let valid = fs::read(&path).unwrap();
    let hash = files::hash(b"original");
    for scenario in ["v1", "proxy", "rollback", "handoff", "delegated", "relocation", "claim"] {
        let mut record: serde_json::Value = serde_json::from_slice(&valid).unwrap();
        match scenario {
            "v1" => {
                record["format"] = json!(1);
                record["current"].as_object_mut().unwrap().remove("layout");
            }
            "proxy" => record["current"]["layout"] = json!("proxy"),
            "rollback" => record["current"]["rollback"] = json!({"version":"1","slots":{}}),
            "handoff" => record["handoff"] = json!(hash),
            "delegated" => record["current"]["external"] = json!({"owner":"overtone","baseline":hash}),
            "relocation" => record["current"]["addons"] = json!({"dxgi":{}}),
            "claim" => record["pending"] = json!({
                "token": files::token().unwrap(), "started": 1,
                "approval": {"target": f.install.id(), "revision": hash, "custody": hash},
                "changes": [{"slot":"d3d12","before":null,"after":files::hash(&before["d3d12.dll"])}]
            }),
            _ => unreachable!(),
        }
        let bytes = serde_json::to_vec(&record).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert!(matches!(f.install.plan(Intent::Remove), Err(Error::Record)), "{scenario}");
        assert!(matches!(f.install.recover(), Err(Error::Record)));
        assert!(f.install.prepare_current("1").is_err());
        assert!(store.source(f.game).eviction("1").is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert_eq!(fs::read(&original).unwrap(), b"original");
        assert_eq!(f.inventory(), before);
    }
    fs::write(path, valid).unwrap();
    f.commit(Intent::Remove);
    assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
}

#[test]
fn existing_standalone_receipts_survive_the_switch_without_adoption() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.fresh();
        let path = f.install.store.base.join(format!("{}.json", &f.install.id()[..64]));
        let mut record: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        record["current"]["external"] = serde_json::Value::Null;
        record["current"]["addons"] = serde_json::json!({});
        if game == Game::Zzz {
            record["format"] = 1.into();
            record["current"].as_object_mut().unwrap().remove("layout");
        }
        fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        f.check("1");
        let plan = f.install.plan(Intent::Ensure { release: "1".into() }).unwrap();
        assert!(plan.ready() && !plan.changed());
        let inventory = plan.local.unwrap();
        assert_eq!(inventory.before.layout, Some(Standalone));
        assert_eq!(inventory.before.files, inventory.after.files);
        fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
        let repair = f.install.plan(Intent::Repair).unwrap();
        assert_eq!(repair.local.as_ref().unwrap().after.files, inventory.before.files);
        repair.apply(&f.install).unwrap();
        let saved = f.install.record().unwrap();
        assert_eq!(saved.format, if game == Game::Zzz { 1 } else { 2 });
        assert_eq!(saved.current.layout, (game == Game::Wuwa).then_some(Standalone));
        let remove = f.install.plan(Intent::Remove).unwrap();
        let local = remove.local.as_ref().unwrap();
        assert_eq!(local.before.files, inventory.before.files);
        assert_eq!(local.after.files, BTreeMap::from([("dxcompiler.dll", files::hash(b"original"))]));
        remove.apply(&f.install).unwrap();
        assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
    }
}

#[test]
fn origin_evidence_must_match_the_receipt_and_legacy_approvals_remain_recoverable() {
    use serde_json::{Value, json};

    let f = installed();
    let before = f.inventory();
    let plan = f.install.plan(Intent::Remove).unwrap();
    interrupt_first_write(&f, &plan);
    assert!(matches!(f.install.registration_status(&Snapshot::capture()), Err(Error::RecoveryRequired)));
    let partial = f.inventory();
    assert_ne!(before, partial);
    let path = f.install.store.base.join(format!("{}.json", &f.install.id()[..64]));
    let mut record: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let origins = &record["pending"]["approval"]["origins"];
    assert_eq!(origins, &json!({"before": {"signed": "1"}, "after": null}));
    for invalid in [
        Value::Null,
        json!({"after":null}),
        json!({"before":{"signed":"1"}}),
        json!({"before":{"signed":"other"},"after":null}),
        json!({"before":{"signed":"1"},"after":{"development":"bad"}}),
    ] {
        record["pending"]["approval"]["origins"] = invalid;
        fs::write(&path, serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(matches!(f.install.pending_deployment(), Err(Error::Record)));
        assert!(matches!(f.install.recover_revision(&plan.revision), Err(Error::Record)));
        assert_eq!(f.inventory(), partial);
    }
    record["pending"]["approval"].as_object_mut().unwrap().remove("origins");
    fs::write(path, serde_json::to_vec(&record).unwrap()).unwrap();
    let pending = f.install.pending_deployment().unwrap().unwrap();
    assert!(pending.origins.is_none());
    assert_eq!(pending.revision.as_ref(), Some(&plan.revision));
    f.install.recover_revision(&plan.revision).unwrap();
    assert_eq!(before, f.inventory());
}
