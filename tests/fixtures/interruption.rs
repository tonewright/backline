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

fn interrupt(f: &Fixture, intent: Intent) {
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
            assert!(matches!(reopened.preflight_external(&["-krqlv=sd".into()]), Err(Error::RecoveryRequired)));
            assert!(matches!(reopened.review_external_current(&["-krqlv=sd".into()]), Err(Error::RecoveryRequired)));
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
    f.stage(Proxy, "1");
    f.stage(Standalone, "1");
    f.stage(Standalone, "2");
    interrupt(&f, Intent::Install { layout: Proxy, release: "1".into() });
    interrupt(&f, MIGRATE);
    interrupt(&f, Intent::RollbackLayout);
    interrupt(&f, Intent::Remove);
    assert_eq!(initial, f.inventory());
    interrupt(&f, Intent::Install { layout: Standalone, release: "1".into() });
    interrupt(&f, Intent::Ensure { release: "2".into() });
    interrupt(&f, Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn standalone_only_journals_recover_the_approved_install_and_last_removal() {
    let f = Fixture::new(Game::Zzz);
    let initial = f.inventory();
    f.stage(Standalone, "1");
    interrupt(&f, Intent::Install { layout: Standalone, release: "1".into() });
    interrupt(&f, Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn final_readback_checks_retained_and_retired_files_before_committing() {
    for name in [SCHEMA, "dxgi.dll"] {
        let f = proxy();
        let before = f.inventory();
        let plan = f.install.plan(MIGRATE).unwrap();
        let path = f.bin.join(name);
        let result = f.install.apply_with_progress(MIGRATE, &plan.revision, |progress| {
            if progress.name == "d3d12.dll" {
                fs::write(&path, "foreign").unwrap();
            }
            true
        });
        assert!(matches!(result, Err(Error::Stale | Error::RecoveryRequired)));
        assert_eq!(f.status().layout, Some(Proxy));
        assert_eq!(fs::read(&path).unwrap(), b"foreign");
        if name == "dxgi.dll" {
            assert!(f.status().recovery_required);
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
        f.stage(Standalone, "1");
        if explicit {
            f.commit(Intent::Install { layout: Standalone, release: "1".into() });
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
