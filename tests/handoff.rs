// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A real child exits before the first poll. Only a direct client handle proves completion.

use std::{fs, path::Path};

use backline_deploy::{Activity, Deployment, Environment, Error, Game, Intent, Placement, Snapshot, Target, prelude};
use prelude::{Activity as Observed, Launch};

#[cfg(target_os = "linux")]
#[test]
fn a_short_linux_label_keeps_the_reexported_observer_busy_without_confirming_a_client() {
    use std::process::{Command, Stdio};

    let scratch = tempfile::tempdir().unwrap();
    // Linux shortens this wrapper's thread label to the entire 15-byte client basename.
    let client = format!("bkl{:08x}.exe", std::process::id());
    let wrapper = scratch.path().join(format!("{client}-wrapper.exe"));
    fs::copy("/bin/cat", &wrapper).unwrap();
    let game = prelude::Game::single(&client).unwrap();
    let mut handoff = prelude::Handoff::new();
    let mut child = Command::new(wrapper).stdin(Stdio::piped()).spawn().unwrap();
    let busy = Snapshot::capture();
    assert!(child.wait().unwrap().success());
    assert_eq!(handoff.observe(&game, &busy), Observed::Running);
    assert!(!handoff.seen_client());
    assert_eq!(handoff.observe(&game, &Snapshot::capture()), Observed::Unknown);
    assert_eq!(handoff.observe(&game, &Snapshot::from_names([client])), Observed::Running);
    assert!(handoff.seen_client());
    assert_eq!(handoff.observe(&game, &Snapshot::capture()), Observed::Idle);
}

#[cfg(target_os = "linux")]
fn prefix(path: &Path) -> prelude::Prefix {
    use std::os::unix::fs::symlink;
    for name in ["Local", "Roaming"] {
        fs::create_dir_all(path.join("drive_c/users/user/AppData").join(name)).unwrap();
    }
    fs::create_dir(path.join("dosdevices")).unwrap();
    symlink("../drive_c", path.join("dosdevices/c:")).unwrap();
    symlink(path.parent().unwrap(), path.join("dosdevices/g:")).unwrap();
    prelude::Prefix::open(path).unwrap()
}

fn route(base: &Path, files: prelude::GameFiles) -> (Environment, Launch) {
    #[cfg(windows)]
    {
        let _ = base;
        let launch = Launch::windows(files).arg("--exact").arg("no-tests-selected");
        (Environment::Windows, launch)
    }
    #[cfg(target_os = "linux")]
    {
        let path = base.join("pfx");
        let target = prelude::LaunchTarget::proton(files, prefix(&path));
        let env = Environment::Proton { prefix: path, guest_user: "user".into() };
        (env, Launch::via(target, "/bin/true"))
    }
}

fn wait_for_fixture_exit(session: &mut prelude::Session) {
    assert!(session.wait_dispatcher().unwrap().success());
    // Windows can still list an exited child. Leave the session's first observation to the test.
    #[cfg(windows)]
    {
        use std::time::{Duration, Instant};

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let activity = Snapshot::capture().activity(session.game());
            if activity != Observed::Running || Instant::now() >= deadline {
                assert_eq!(activity, Observed::Idle, "fixture did not disappear after exit");
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn bound_session_needs_the_right_selection_and_fresh_dispatch() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path();
    let root = base.join("game");
    let other = base.join("other");
    let library = base.join("mods");
    for dir in [&root, &other, &library] {
        fs::create_dir(dir).unwrap();
    }
    fs::copy(std::env::current_exe().unwrap(), root.join("Backline-Example.exe")).unwrap();
    fs::copy(std::env::current_exe().unwrap(), other.join("Backline-Example.exe")).unwrap();
    let game = Game::Example;
    let description = game.description().unwrap();
    let (environment, launch) = route(base, description.at(&root).unwrap());
    let store = Deployment::open(base.join("state")).unwrap();
    let target = Target { game, root: root.clone(), library, environment, placement: Placement::GameLocal };
    let install = store.register(target.clone()).unwrap();
    store.source(game).stage("demo-1", base).unwrap();
    let plan = install.plan(Intent::Ensure { release: "demo-1".into() }).unwrap();
    let hold = install.prepare_start("demo-1", &plan.revision).unwrap();

    let other_files = description.at(&other).unwrap();
    #[cfg(windows)]
    let wrong = Launch::windows(other_files).arg("--exact").arg("no-tests-selected");
    #[cfg(target_os = "linux")]
    let wrong = Launch::via(prelude::LaunchTarget::proton(other_files, launch.target().prefix().unwrap().clone()), "/bin/true");
    assert!(matches!(install.begin_launch(&hold.token, wrong.clone()), Err(Error::Stale)));
    #[cfg(target_os = "linux")]
    {
        let wrong = prelude::LaunchTarget::proton(description.at(&root).unwrap(), prefix(&base.join("other-prefix")));
        let launch = Launch::via(wrong, "/bin/true");
        assert!(matches!(install.begin_launch(&hold.token, launch), Err(Error::Stale)));
    }
    let unsupported = Launch::new(launch.target().clone(), prelude::Route::External);
    assert!(matches!(install.begin_launch(&hold.token, unsupported), Err(Error::Setup(_))));
    assert_eq!(install.status(&Snapshot::capture()).unwrap().activity, Activity::Prepared);
    let request = install.begin_launch(&hold.token, launch.clone()).unwrap();
    assert!(matches!(install.begin_dispatch(&hold.token), Err(Error::Stale)));
    let id = request.binding().to_owned();
    // Even the correct ID does not authorize handle evidence for another installation.
    let mut other_session = wrong.bind(id.clone()).start().unwrap();
    wait_for_fixture_exit(&mut other_session);
    assert!(matches!(install.observe_session(&mut other_session), Err(Error::Stale)));
    drop(other_session);
    let mut reused = launch.clone().bind(id.clone()).start().unwrap();
    wait_for_fixture_exit(&mut reused);
    assert!(matches!(install.observe_session(&mut reused), Err(Error::Stale)));
    drop(reused);
    let mut session = request.start().unwrap();
    wait_for_fixture_exit(&mut session);
    let reopened = Deployment::open(base.join("state")).unwrap().target(install.id()).unwrap();
    // The external observer has no handle and never saw a client.
    assert_eq!(reopened.observe(&id).unwrap(), Activity::Unknown);
    let (observed, snapshot) = reopened.observe_session(&mut session).unwrap();
    #[cfg(windows)]
    {
        assert_eq!(observed, Observed::Idle);
        assert_eq!(install.status(&snapshot).unwrap().activity, Activity::Idle);
    }
    #[cfg(target_os = "linux")]
    {
        assert_eq!(observed, Observed::Unknown);
        let status = install.status(&snapshot).unwrap();
        assert_eq!(status.activity, Activity::Unknown);
        assert!(matches!(install.plan(Intent::Remove), Err(Error::Held(_))));
        // The entire fixture was /bin/true. It cannot issue a delayed start.
        install.reconcile_cancelled(&status.hold_revision.unwrap()).unwrap();
    }

    let second = install.prepare_current("demo-1").unwrap();
    let pending = install.begin_launch(&second.token, launch.clone()).unwrap();
    assert_ne!(pending.binding(), id);
    assert!(matches!(install.observe_session(&mut session), Err(Error::Stale)));
    assert!(matches!(install.observe(&id), Err(Error::Stale)));
    drop(pending);
    let status = install.status(&Snapshot::capture()).unwrap();
    assert_eq!(status.activity, Activity::Unknown);
    install.reconcile_cancelled(&status.hold_revision.unwrap()).unwrap();
    // An ID issued for an external owner cannot be converted into a direct client receipt.
    let third = install.prepare_current("demo-1").unwrap();
    let external = install.begin_dispatch(&third.token).unwrap();
    let mut unapproved = launch.clone().bind(external.session).start().unwrap();
    wait_for_fixture_exit(&mut unapproved);
    assert!(matches!(install.observe_session(&mut unapproved), Err(Error::Stale)));
    let status = install.status(&Snapshot::capture()).unwrap();
    assert_eq!(status.activity, Activity::Unknown);
    install.reconcile_cancelled(&status.hold_revision.unwrap()).unwrap();
    install.plan(Intent::Remove).unwrap().apply(&install).unwrap();
    install.unregister().unwrap();

    let install = store.register(Target { placement: Placement::ManagedExternal, ..target }).unwrap();
    install.plan(Intent::Ensure { release: "demo-1".into() }).unwrap().apply(&install).unwrap();
    let profile = backline_deploy::LaunchProfile {
        arguments: launch.game_arguments().unwrap_or_default().iter()
            .map(|s| s.to_str().unwrap().to_owned()).collect(),
        tools: vec![],
    };
    let hold = install.prepare_activation("demo-1", &profile).unwrap();
    assert!(matches!(install.begin_launch(&hold.token, launch.clone()), Err(Error::Blocked)));
    let changed = launch.clone().arg("--different");
    #[cfg(windows)]
    assert!(matches!(install.begin_activation_launch(&hold.token, &profile, changed.clone()), Err(Error::Stale)));
    install.cancel(&hold.token).unwrap();
    let identity = backline_deploy::PresentationIdentity { v: 1, sha256: "cd".repeat(32) };
    #[cfg(windows)]
    {
        let raw = Launch::windows(description.at(&root).unwrap()).windows_raw("--exact no-tests-selected");
        assert!(matches!(install.prepare_bound_activation_launch("demo-1", &profile, &identity, &raw),
                         Err(Error::Setup(_))));
    }
    #[cfg(target_os = "linux")]
    {
        fs::write(base.join("proton"), "fixture").unwrap();
        let umu = Launch::umu(description.at(&root).unwrap(), launch.target().prefix().unwrap().clone(),
                              prelude::Umu::new("/bin/true", base)).arg("--different");
        assert!(matches!(install.prepare_bound_activation_launch("demo-1", &profile, &identity, &umu),
                         Err(Error::Stale)));
    }
    let hold = install.prepare_bound_activation_launch("demo-1", &profile, &identity, &launch).unwrap();
    assert!(matches!(install.begin_bound_activation(&hold.token, &profile, &identity), Err(Error::Stale)));
    assert!(matches!(install.begin_activation_launch(&hold.token, &profile, launch.clone()), Err(Error::Stale)));
    assert!(matches!(install.begin_bound_activation_launch(&hold.token, &profile, &identity, changed), Err(Error::Stale)));
    #[cfg(target_os = "linux")]
    {
        let other_env = launch.clone().env("FIXTURE_RUNNER", "changed");
        assert!(matches!(install.begin_bound_activation_launch(&hold.token, &profile, &identity, other_env), Err(Error::Stale)));
    }
    let request = install.begin_bound_activation_launch(&hold.token, &profile, &identity, launch).unwrap();
    let mut managed = request.start().unwrap();
    wait_for_fixture_exit(&mut managed);
    let (observed, snapshot) = install.observe_session(&mut managed).unwrap();
    if cfg!(windows) {
        assert_eq!(observed, Observed::Idle);
    } else {
        assert_eq!(observed, Observed::Unknown);
        let status = install.status(&snapshot).unwrap();
        install.reconcile_cancelled(&status.hold_revision.unwrap()).unwrap();
    }
}
