// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Real receipts and holds, inert bytes and simulated observation. No launcher is started.

use super::*;

fn configured() -> Fixture {
    let f = Fixture::new(Game::Wuwa);
    let edit = f.install.settings(Edit::Paths).unwrap();
    f.install.configure(edit.edit, &edit.revision).unwrap();
    f
}

#[test]
fn current_play_is_reviewed_single_use_and_separate_from_trials_and_direct_starts() {
    if spawned() {
        return;
    }
    let f = configured();
    let install = &f.install;
    let implicit = options("-krqlv=sd");
    assert!(install.review_external_current(&implicit).is_err());
    let initial = f.inventory();
    f.stage(Proxy, "1");
    f.commit(Intent::Ensure { release: "1".into() });
    assert!(matches!(install.review_external_current(&implicit), Err(Error::Blocked)));
    f.commit(Intent::Remove);
    f.fresh(Standalone);
    let before = f.inventory();
    let reviewed = install.review_external_current(&implicit).unwrap();
    assert_eq!(reviewed.preflight.graphics, GraphicsSelection::ImplicitUnconfirmed);
    assert_eq!(reviewed.preflight, install.preflight_external(&implicit).unwrap());
    assert_eq!(reviewed.deployment_revision, install.plan(Intent::Repair).unwrap().revision);
    assert_eq!(reviewed.release, "1");
    assert_eq!(reviewed.generation, f.status().generation);
    assert!(f.status().rollback_release.is_none());
    assert!(install.preflight(&implicit).is_err());
    assert!(install.prepare_external_trial("1", &reviewed.preflight, &reviewed.deployment_revision).is_err());
    for bad in ["", "-dx11 -krqlv=sd", "-dx12 -d3d12 -krqlv=sd", "-krqlv=sd -extra"] {
        assert!(install.review_external_current(&options(bad)).is_err());
    }
    let mut stale = reviewed.clone();
    stale.generation += 1;
    assert!(matches!(install.prepare_external_current(&stale), Err(Error::Stale)));
    stale = reviewed.clone();
    stale.preflight.graphics = GraphicsSelection::ExplicitDx12;
    assert!(matches!(install.prepare_external_current(&stale), Err(Error::Stale)));
    let normal = install.prepare_current("1").unwrap();
    assert!(install.begin_external_current(&normal.token, &implicit).is_err());
    install.cancel(&normal.token).unwrap();

    let reserve = || install.prepare_external_current(&reviewed);
    let guard = install.read_guard().unwrap();
    assert!(matches!(reserve(), Err(Error::Busy)));
    drop(guard);
    let hold = reserve().unwrap();
    let token = &hold.token;
    assert!(hold.report.changed.is_empty() && hold.activation.is_none());
    assert!(reserve().is_err());
    assert!(install.plan(Intent::Remove).is_err());
    assert!(install.begin_dispatch(token).is_err());
    assert!(install.begin_external_trial(token, &implicit).is_err());
    let game = f.game.description().unwrap().at(f.temp.path().join("game")).unwrap();
    assert!(install.begin_launch(token, Launch::windows(game).arg("-dx12").arg("-krqlv=sd")).is_err());
    assert!(install.begin_external_current(token, &options("-d3d11 -krqlv=sd")).is_err());
    assert!(matches!(install.begin_external_current(token, &options("-dx12 -krqlv=sd")), Err(Error::Stale)));
    assert_eq!(f.status().activity, Activity::Prepared);
    install.cancel(token).unwrap();
    assert!(install.begin_external_current(token, &implicit).is_err());

    let hold = reserve().unwrap();
    let reopened = Deployment::isolated(f.temp.path()).unwrap().target(install.id()).unwrap();
    let sent = reopened.begin_external_current(&hold.token, &implicit).unwrap();
    assert!(install.begin_external_current(&hold.token, &implicit).is_err());
    assert!(install.cancel(&hold.token).is_err());
    assert!(install.reconcile_cancelled("wrong").is_err());
    let poll = |name| install.observe_fixture(&sent.session, Snapshot::from_names([name])).unwrap();
    assert_eq!(poll("idle"), Activity::Unknown);
    assert_eq!(poll(f.game.images()[0]), Activity::Running);
    assert_eq!(poll("idle"), Activity::Unknown);
    assert!(reserve().is_err());
    assert_eq!(poll(f.game.images()[1]), Activity::Running);
    let fault = Snapshot::failed(std::io::Error::other("incomplete"));
    assert_eq!(install.observe_fixture(&sent.session, fault).unwrap(), Activity::Unknown);
    assert_eq!(poll("idle"), Activity::Idle);
    assert_eq!(f.inventory(), before);
    assert_eq!(f.status().generation, reviewed.generation);

    let explicit = options("-dx12 -krqlv=sd");
    let review = install.review_external_current(&explicit).unwrap();
    assert_eq!(review.preflight.graphics, GraphicsSelection::ExplicitDx12);
    let hold = install.prepare_external_current(&review).unwrap();
    assert!(install.begin_external_current(&hold.token, &options("-d3d12 -krqlv=sd")).is_err());
    install.begin_external_current(&hold.token, &explicit).unwrap();
    install.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
    f.commit(Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn current_play_rechecks_the_signed_binding_route_custody_and_original() {
    if spawned() {
        return;
    }
    let f = configured();
    let install = &f.install;
    f.fresh(Standalone);
    let root = f.temp.path().join("game");
    fs::create_dir_all(root.join("Client/Content/UHD")).unwrap();
    let listing = root.join("launcherDownloadConfig.json");
    fs::write(&listing, r#"{"bundles":{"UHD":{"version":"1.0.0"}}}"#).unwrap();
    let args = options("-krqlv=uhd");
    let review = install.review_external_current(&args).unwrap();
    let hold = install.prepare_external_current(&review).unwrap();
    let begin = || install.begin_external_current(&hold.token, &args);
    let custody = f.temp.path().join("Overtone/handoffs").join(format!("{}.json", &install.id()[..64]));
    let identity = install.record().unwrap().identity;
    let release = serde_json::json!({"format":1, "identity":identity, "to":"backline", "state":"released", "after":{}});
    fs::write(&custody, release.to_string()).unwrap();
    assert!(begin().is_err());
    fs::remove_file(custody).unwrap();
    let tool = f.bin.join("winhttp.dll");
    fs::write(&tool, b"foreign").unwrap();
    assert!(begin().is_err());
    fs::remove_file(tool).unwrap();
    for path in [isolated(), listing, f.bin.join("d3d12.dll"), f.bin.join(SCHEMA), f.cached(b"original")] {
        let saved = fs::read(&path).unwrap();
        fs::write(&path, [saved.as_slice(), b" "].concat()).unwrap();
        assert!(begin().is_err(), "{path:?}");
        fs::write(path, saved).unwrap();
    }
    assert_eq!(f.status().activity, Activity::Prepared);
    install.cancel(&hold.token).unwrap();
    fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
    assert!(install.review_external_current(&args).is_err());
    assert!(install.prepare_external_current(&review).is_err());
    assert!(!f.bin.join("d3d12.dll").exists());
    f.commit(Intent::Repair);
    assert!(matches!(install.prepare_external_current(&review), Err(Error::Stale)));
    let fresh = install.review_external_current(&args).unwrap();
    f.publish(&catalog(2));
    install.store.resolve(Game::Zzz, "1", f.temp.path()).unwrap();
    assert!(matches!(install.prepare_external_current(&fresh), Err(Error::Stale)));
    let fresh = install.review_external_current(&args).unwrap();
    let hold = install.prepare_external_current(&fresh).unwrap();
    // A different game can advance the store-wide catalog during the reservation.
    f.publish(&catalog(3).replace("contracts =", "withdrawn = true\ncontracts ="));
    assert!(install.store.resolve(Game::Zzz, "1", f.temp.path()).is_err());
    assert_eq!(install.store.accepted_catalog().unwrap().unwrap().sequence(), 3);
    assert!(matches!(install.begin_external_current(&hold.token, &args), Err(Error::Release(_))));
    assert!(install.begin_dispatch(&hold.token).is_err());
    install.cancel(&hold.token).unwrap();
    assert!(matches!(install.review_external_current(&args), Err(Error::Release(_))));
    f.commit(Intent::Remove);
    assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
}

#[test]
fn current_play_preserves_borrowed_support_and_refuses_proxy_and_migrated_receipts() {
    if spawned() {
        return;
    }
    let f = configured();
    let args = options("-krqlv=sd");
    let review = || f.install.review_external_current(&args);
    fs::write(f.bin.join("dxcompiler.dll"), COMPILER).unwrap();
    f.fresh(Standalone);
    let approved = review().unwrap();
    let path = f.bin.join("dxcompiler.dll");
    fs::remove_file(&path).unwrap();
    assert!(review().is_err());
    assert!(f.install.prepare_external_current(&approved).is_err());
    assert!(!path.exists());
    fs::write(&path, COMPILER).unwrap();
    f.commit(Intent::Remove);
    assert_eq!(fs::read(&path).unwrap(), COMPILER);
    f.fresh(Proxy);
    assert!(matches!(review(), Err(Error::Blocked)));
    f.stage(Standalone, "1");
    f.commit(MIGRATE);
    assert!(matches!(review(), Err(Error::Blocked)));
    fs::remove_file(f.cached(package(STUB, "1").as_bytes())).unwrap();
    assert!(f.install.plan(Intent::RollbackLayout).is_err());
    assert!(matches!(review(), Err(Error::Blocked)));
    assert!(f.install.prepare_external_current(&approved).is_err());
    assert_eq!(f.status().activity, Activity::Idle);
}
