// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exercise the public handoff without starting a game. Only the process observations are simulated.

use super::*;

#[cfg(windows)]
#[test]
fn zzz_direct_start_resumes_only_the_saved_dispatch() {
    if spawned() {
        return;
    }
    let f = Fixture::new(Game::Zzz);
    let install = &f.install;
    let paths = install.settings(Edit::Paths).unwrap();
    install.configure(paths.edit, &paths.revision).unwrap();
    f.fresh();
    let before = f.inventory();
    let generation = f.status().generation;
    let root = f.temp.path().join("game");
    let launch = {
        let guard = install.read_guard().unwrap();
        let selection = guard.registration().unwrap();
        assert_eq!(selection.target.root, root);
        let files = selection.target.game.description().unwrap().at(&root).unwrap();
        guard.check().unwrap();
        Launch::windows(files).arg("-force-d3d12")
    };
    install.preflight(&options("-force-d3d12")).unwrap();
    assert!(install.prepare_current("2").is_err());
    let hold = install.prepare_current("1").unwrap();
    let slot = f.bin.join("d3d12.dll");
    fs::write(&slot, b"other build").unwrap();
    assert!(install.begin_launch(&hold.token, launch.clone()).is_err());
    assert_eq!(fs::read(&slot).unwrap(), b"other build");
    install.cancel(&hold.token).unwrap();
    fs::write(&slot, &before["d3d12.dll"]).unwrap();

    let hold = install.prepare_current("1").unwrap();
    let bound = install.begin_launch(&hold.token, launch.clone()).unwrap();
    let session = bound.binding().to_owned();
    drop(bound); // Simulate process loss before the caller can keep a live session.
    assert!(install.begin_launch(&hold.token, launch).is_err());
    assert!(install.cancel(&hold.token).is_err());

    let reopen = || Deployment::isolated(f.temp.path()).unwrap().target(install.id()).unwrap();
    let idle = || Snapshot::from_names(["idle"]);
    let image = f.bin.join(f.game.images()[1]);
    fs::remove_file(&image).unwrap();
    assert!(reopen().registration_status(&idle()).is_err());
    assert!(reopen().observe(&hold.token).is_err());
    assert_eq!(reopen().observe_with_snapshot(&session).unwrap().0, Activity::Unknown);
    assert_eq!(reopen().observe_fixture(&session, idle()).unwrap(), Activity::Unknown);
    assert!(reopen().plan(Intent::Remove).is_err());
    let client = Snapshot::from_names(["ZenlessZoneZero.exe"]);
    assert_eq!(reopen().observe_fixture(&session, client).unwrap(), Activity::Running);
    let failed = Snapshot::failed(std::io::Error::other("scan failed"));
    assert_eq!(reopen().observe_fixture(&session, failed).unwrap(), Activity::Unknown);
    assert!(reopen().prepare_current("1").is_err());
    assert_eq!(reopen().observe_fixture(&session, idle()).unwrap(), Activity::Idle);
    assert!(reopen().observe(&session).is_err());
    fs::write(&image, b"client").unwrap();
    assert_eq!(f.status().generation, generation);
    assert_eq!(f.inventory(), before);
}

#[test]
fn loose_builds_cannot_relabel_signed_standalone_or_change_the_floor() {
    #[cfg(windows)]
    if spawned() {
        return;
    }
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.fresh();
        let before = f.inventory();
        let status = f.status();
        let store = &f.install.store;
        let floor = store.accepted_catalog().unwrap().unwrap();
        let source = store.source(game).at_catalog(&floor);
        let dir = f.temp.path();
        assert!(source.resolve("dev", dir).is_err());
        assert!(f.install.plan(Intent::Ensure { release: "dev".into() }).is_err());

        // Supply all missing files at their signed lengths, changing one runtime byte.
        for artifact in source.missing("2").unwrap() {
            let mut input = package(&artifact.name, "2").into_bytes();
            if artifact.name == RUNTIME {
                input[0] ^= 1;
            }
            fs::write(dir.join(&artifact.name), input).unwrap();
        }
        assert!(matches!(source.stage("2", dir), Err(Error::Release(_))));
        assert!(source.missing("2").unwrap().iter().any(|a| a.name == RUNTIME));
        assert_eq!(f.status().generation, status.generation);
        assert_eq!(f.inventory(), before);
        let current = store.accepted_catalog().unwrap().unwrap();
        assert_eq!(current.sequence(), floor.sequence());
        assert_eq!(current.digest(), floor.digest());

        f.stage("2");
        f.commit(Intent::Ensure { release: "2".into() });
        f.check("2");
        f.commit(Intent::Remove);
        assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
    }
}

#[test]
fn registration_status_observes_holds_without_advancing_or_authorizing_them() {
    #[cfg(windows)]
    if spawned() {
        return;
    }
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        let install = &f.install;
        let idle = Snapshot::from_names(["idle"]);
        let running = Snapshot::from_names([game.images()[1]]);
        let failed = Snapshot::failed(std::io::Error::other("scan failed"));
        let names = || fs::read_dir(&install.store.base).unwrap()
            .map(|entry| entry.unwrap().file_name()).collect::<std::collections::BTreeSet<_>>();
        let before = names();
        let (empty, status) = install.registration_status(&idle).unwrap();
        assert_eq!(names(), before);
        assert!(status.origin().is_none());
        let busy = || assert!(matches!(install.registration_status(&idle), Err(Error::Busy)));
        let registry = install.store.lock().unwrap();
        busy();
        drop(registry);
        let destination = install.store.destination_lock(&install.id()[..64], true).unwrap();
        busy();
        drop(destination);
        let image = install.store.image_lock(game, true).unwrap();
        busy();
        drop(image);
        let paths = install.settings(Edit::Paths).unwrap();
        install.configure(paths.edit, &paths.revision).unwrap();
        f.fresh();
        let guard = install.read_guard().unwrap();
        let registration = guard.registration().unwrap();
        assert_eq!(empty.directory_identity, registration.directory_identity);
        let sample = |snapshot: &Snapshot, expected| {
            let (selected, status) = install.registration_status(snapshot).unwrap();
            assert_eq!(selected.id, install.id());
            assert_eq!(selected.id, status.id);
            assert_eq!(selected.target, registration.target);
            assert_eq!(selected.directory_identity, registration.directory_identity);
            assert_eq!(selected.view, registration.view);
            assert_eq!(selected.view, status.view);
            assert_eq!(selected.bindings, status.bindings);
            assert_eq!(status.activity, expected);
            assert_eq!(status.origin(), Some(crate::RuntimeOrigin::Signed("1".into())));
            assert_eq!(serde_json::to_value(&status).unwrap(), serde_json::to_value(install.status(snapshot).unwrap()).unwrap());
            status.hold_revision
        };
        assert_eq!(sample(&running, Activity::Running), None);
        drop(guard);
        let hold = install.prepare_current("1").unwrap();
        let prepared = sample(&idle, Activity::Prepared).unwrap();
        assert_eq!(sample(&failed, Activity::Unknown).unwrap(), prepared);
        assert!(matches!(install.read_guard(), Err(Error::Held(Activity::Prepared))));
        assert!(matches!(install.store.lookup_guarded(game, &empty.target.root), Err(Error::Held(_))));
        let dispatch = install.begin_dispatch(&hold.token).unwrap();
        let sent = sample(&idle, Activity::Unknown).unwrap();
        assert_ne!(prepared, sent);
        assert_eq!(sample(&running, Activity::Running).unwrap(), sent);
        assert_eq!(sample(&idle, Activity::Unknown).unwrap(), sent);
        assert!(matches!(install.read_guard(), Err(Error::Held(Activity::Unknown))));
        // The dashboard sample cannot record a client sighting, clear the hold or inspect backups.
        assert_eq!(install.observe(&dispatch.session).unwrap(), Activity::Unknown);
        let dll = f.bin.join("d3d12.dll");
        fs::remove_file(&dll).unwrap();
        fs::create_dir(&dll).unwrap();
        fs::remove_file(f.cached(b"original")).unwrap();
        assert_eq!(sample(&idle, Activity::Unknown).unwrap(), sent);
        fs::rename(&f.library, f.temp.path().join("old-library")).unwrap();
        fs::create_dir(&f.library).unwrap();
        assert!(matches!(install.registration_status(&idle), Err(Error::Stale)));
        install.reconcile_cancelled(&sent).unwrap();
    }
}
