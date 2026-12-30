// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public consumer tests in disposable installations.

use std::{fs, path::PathBuf};

use backline_deploy::{Action, Activity, Deployment, Environment, Error, Game, Installation, Intent, Placement, Snapshot, Target};

#[path = "lifecycle/managed.rs"]
mod managed;
#[path = "lifecycle/discovery.rs"]
mod discovery;

struct Fixture {
    _scratch: tempfile::TempDir,
    state: PathBuf,
    target: Target,
    store: Deployment,
    install: Installation,
    slot: PathBuf,
}

fn fixture() -> Fixture {
    with_placement(Placement::GameLocal)
}

fn with_placement(placement: Placement) -> Fixture {
    let scratch = tempfile::tempdir().unwrap();
    let state = scratch.path().join("state");
    let store = Deployment::open(&state).unwrap();
    let root = scratch.path().join("ゲーム folder");
    let library = scratch.path().join("library");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&library).unwrap();
    fs::write(root.join("Backline-Example.exe"), b"fixture").unwrap();
    let slot = root.join("backline-example.txt");
    let target = Target {
        game: Game::Example, root, library,
        placement, environment: Environment::Windows,
    };
    let install = store.register(target.clone()).unwrap();
    for release in ["demo-1", "demo-2"] {
        store.source(Game::Example).stage(release, scratch.path()).unwrap();
    }
    Fixture { _scratch: scratch, state, target, store, install, slot }
}

fn ensure(version: &str) -> Intent {
    Intent::Ensure { release: version.into() }
}

fn apply(install: &Installation, intent: Intent) -> u64 {
    let plan = install.plan(intent.clone()).unwrap();
    assert!(plan.ready());
    install.apply(intent, &plan.revision).unwrap().generation
}

#[test]
fn deployment_intents_reject_layout_selection_and_retired_writers() {
    assert!(serde_json::from_str::<Environment>(r#"{"kind":"windows","prefix":"ignored"}"#).is_err());
    for input in [
        r#"{"action":"install","layout":"standalone","release":"1"}"#,
        r#"{"action":"ensure","layout":"proxy","release":"1"}"#,
        r#"{"action":"remove","layout":"proxy"}"#,
        r#"{"action":"disable","release":"1"}"#,
        r#"{"action":"repair","owner":"other"}"#,
        r#"{"action":"migrate_layout","layout":"standalone"}"#,
        r#"{"action":"rollback_layout"}"#,
        r#"{"action":"delegate","owner":"other"}"#,
        r#"{"action":"reclaim","owner":"other"}"#,
        r#"{"action":"set_addon","proxy":"dxgi","enabled":false}"#,
    ] {
        assert!(serde_json::from_str::<Intent>(input).is_err(), "{input}");
    }
}

#[test]
fn local_runner_rechecks_fresh_inputs_and_rejects_all_other_dispatch_paths() {
    use backline_deploy::{LaunchProfile, PresentationIdentity};

    let f = fixture();
    apply(&f.install, ensure("demo-1"));
    let profile = LaunchProfile { arguments: vec!["-test".into()], tools: vec![] };
    let id = PresentationIdentity { v: 1, sha256: "ab".repeat(32) };
    let other = PresentationIdentity { v: 1, sha256: "bc".repeat(32) };
    let i = &f.install;
    assert!(i.prepare_bound_activation("demo-1", &profile, &id).is_err());
    let hold = i.prepare_runner("demo-1", &profile, &id).unwrap();
    assert!(hold.activation.is_none());
    let token = &hold.token;
    assert!(i.begin_dispatch(token).is_err());
    assert!(i.begin_external_play(token, &profile.arguments).is_err());
    assert!(i.begin_bound_activation(token, &profile, &id).is_err());
    assert!(i.begin_runner(token, &profile, &other).is_err());
    assert!(i.begin_runner(token, &LaunchProfile::default(), &id).is_err());
    fs::write(&f.slot, b"changed").unwrap();
    assert!(i.begin_runner(token, &profile, &id).is_err());
    fs::write(&f.slot, b"demo-1").unwrap();
    let reopened = Deployment::open(&f.state).unwrap().target(i.id()).unwrap();
    let sent = reopened.begin_runner(token, &profile, &id).unwrap();
    assert!(i.begin_runner(token, &profile, &id).is_err());
    assert_eq!(i.observe(&sent.session).unwrap(), Activity::Unknown);
}

#[test]
fn a_game_without_a_manual_play_policy_cannot_request_implicit_graphics() {
    let f = fixture();
    f.install.preflight(&[]).unwrap();
    assert!(matches!(f.install.preflight_external(&[]), Err(Error::Blocked)));
    assert!(matches!(f.install.preflight_external(&["-krqlv=sd".into()]), Err(Error::Blocked)));
}

#[test]
fn install_repeat_update_repair_remove() {
    let f = fixture();
    let plan = f.install.plan(ensure("demo-1")).unwrap();
    assert!(plan.ready() && plan.changed());
    assert!(!f.slot.exists());
    assert_eq!(apply(&f.install, ensure("demo-1")), 1);
    let installed = f.install.inspect().unwrap();
    assert!(installed.slots[0].owned && !installed.slots[0].drifted);
    let modified = f.slot.metadata().unwrap().modified().unwrap();
    assert!(!f.install.plan(Intent::Repair).unwrap().changed());
    assert_eq!(apply(&f.install, ensure("demo-1")), 1);
    assert_eq!(modified, f.slot.metadata().unwrap().modified().unwrap());
    assert_eq!(apply(&f.install, ensure("demo-2")), 2);
    assert_eq!(fs::read(&f.slot).unwrap(), b"demo-2");
    fs::remove_file(&f.slot).unwrap();
    assert_eq!(apply(&f.install, Intent::Repair), 3);
    assert_eq!(fs::read(&f.slot).unwrap(), b"demo-2");
    assert_eq!(apply(&f.install, Intent::Remove), 4);
    assert_eq!(apply(&f.install, Intent::Remove), 4);
    assert!(!f.slot.exists());
    f.install.unregister().unwrap();
    assert!(f.store.target(f.install.id()).is_err());
}

#[test]
fn matching_preexisting_file_is_borrowed() {
    let f = fixture();
    fs::write(&f.slot, "demo-1").unwrap();
    assert_eq!(f.install.plan(ensure("demo-1")).unwrap().steps[0].action, Action::Borrow);
    apply(&f.install, ensure("demo-1"));
    assert!(!f.install.plan(ensure("demo-2")).unwrap().ready());
    apply(&f.install, Intent::Remove);
    assert_eq!(fs::read(&f.slot).unwrap(), b"demo-1");
}

#[test]
fn stale_and_blocked_plans_never_touch_the_foreign_occupant() {
    let f = fixture();
    let review = f.install.plan(ensure("demo-1")).unwrap();
    fs::write(&f.slot, "foreign").unwrap();
    assert!(matches!(f.install.apply(review.intent, &review.revision), Err(Error::Stale)));
    let blocked = f.install.plan(ensure("demo-1")).unwrap();
    assert!(!blocked.ready() && !blocked.changed());
    assert!(matches!(f.install.apply(blocked.intent, &blocked.revision), Err(Error::Blocked)));
    assert_eq!(fs::read(f.slot).unwrap(), b"foreign");
}

#[test]
fn edited_managed_files_are_left_alone() {
    let f = fixture();
    apply(&f.install, ensure("demo-1"));
    fs::write(&f.slot, "demo-X").unwrap();
    assert!(f.install.inspect().unwrap().slots[0].drifted);
    assert!(!f.install.plan(Intent::Repair).unwrap().ready());
    apply(&f.install, Intent::Remove);
    assert_eq!(fs::read(f.slot).unwrap(), b"demo-X");
}

#[test]
fn removal_survives_loss_of_profile_and_client() {
    let f = fixture();
    apply(&f.install, ensure("demo-1"));
    fs::remove_dir(&f.target.library).unwrap();
    fs::remove_file(f.target.root.join("Backline-Example.exe")).unwrap();
    assert!(f.install.plan(Intent::Repair).is_err());
    apply(&f.install, Intent::Remove);
    assert!(!f.slot.exists());
}

#[test]
fn rebind_invalidates_handles_and_approvals() {
    let f = fixture();
    let old = f.install.plan(ensure("demo-1")).unwrap();
    f.install.unregister().unwrap();
    let next = f.store.register(f.target).unwrap();
    assert_ne!(f.install.id(), next.id());
    assert!(f.install.plan(Intent::Remove).is_err());
    assert!(matches!(next.apply(old.intent, &old.revision), Err(Error::Stale)));
}

#[test]
fn pending_handoff_survives_reopen_and_never_grants_two_starts() {
    let f = fixture();
    let plan = f.install.plan(ensure("demo-1")).unwrap();
    let hold = f.install.prepare_start("demo-1", &plan.revision).unwrap();
    let reopened = Deployment::open(&f.state).unwrap().target(f.install.id()).unwrap();
    let status = reopened.status(&Snapshot::capture()).unwrap();
    assert_eq!(status.activity, Activity::Prepared);
    assert!(matches!(reopened.plan(Intent::Remove), Err(Error::Held(_))));
    assert!(reopened.begin_dispatch("wrong").is_err());
    let sent = reopened.begin_dispatch(&hold.token).unwrap();
    assert!(f.install.begin_dispatch(&hold.token).is_err());
    assert!(f.install.cancel(&hold.token).is_err());
    let (observed, snapshot) = f.install.observe_with_snapshot(&sent.session).unwrap();
    assert_eq!(observed, Activity::Unknown);
    assert_eq!(f.install.status(&snapshot).unwrap().activity, Activity::Unknown);
    assert!(reopened.reconcile_cancelled(&status.hold_revision.unwrap()).is_err());
    let sent = reopened.status(&Snapshot::capture()).unwrap().hold_revision.unwrap();
    reopened.reconcile_cancelled(&sent).unwrap();
    let next = f.install.prepare_current("demo-1").unwrap();
    f.install.cancel(&next.token).unwrap();
    assert!(f.install.begin_dispatch(&next.token).is_err());
    let lost = f.install.prepare_current("demo-1").unwrap();
    f.install.begin_dispatch(&lost.token).unwrap();
    f.store.clear_abandoned().unwrap();
    assert_eq!(f.install.status(&Snapshot::capture()).unwrap().activity, Activity::Idle);
}

#[test]
fn status_never_requires_game_access() {
    let f = fixture();
    fs::remove_file(f.target.root.join("Backline-Example.exe")).unwrap();
    fs::remove_dir(f.target.root).unwrap();
    let failed = Snapshot::failed(std::io::ErrorKind::PermissionDenied.into());
    assert_eq!(f.install.status(&failed).unwrap().activity, Activity::Unknown);
    let running = Snapshot::from_names(["BACKLINE-example.EXE"]);
    assert_eq!(f.install.status(&running).unwrap().activity, Activity::Running);
}

#[test]
fn export_is_a_copy_and_prefix_only_cannot_fall_back() {
    let mut f = fixture();
    let bundle = f.store.export(Game::Example, "demo-1").unwrap();
    assert!(bundle.join("manifest.json").is_file());
    fs::write(bundle.join("backline-example.txt"), "changed").unwrap();
    apply(&f.install, ensure("demo-1"));
    assert_eq!(fs::read(&f.slot).unwrap(), b"demo-1");
    f.target.placement = Placement::PrefixOnly;
    assert!(matches!(f.store.register(f.target), Err(Error::LayoutUnverified)));
}

#[test]
fn hard_links_and_ambiguous_names_are_refused() {
    let f = fixture();
    let other = f.target.library.join("keep.txt");
    fs::write(&other, "mine").unwrap();
    fs::hard_link(&other, &f.slot).unwrap();
    assert!(matches!(f.install.plan(ensure("demo-1")), Err(Error::UnsafePath(_))));
    fs::remove_file(&f.slot).unwrap();
    fs::write(f.target.root.join("BACKLINE-EXAMPLE.TXT"), "mine").unwrap();
    assert!(matches!(f.install.plan(ensure("demo-1")), Err(Error::UnsafePath(_))));
}

#[cfg(unix)]
#[test]
fn proton_maps_existing_guest_paths_and_rejects_links() {
    use std::os::unix::fs::symlink;
    let mut f = fixture();
    f.install.unregister().unwrap();
    let prefix = f._scratch.path().join("prefix");
    for folder in ["Roaming", "Local"] {
        fs::create_dir_all(prefix.join("drive_c/users/alex/AppData").join(folder)).unwrap();
    }
    fs::create_dir(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    symlink(f._scratch.path(), prefix.join("dosdevices/g:")).unwrap();
    f.target.environment = Environment::Proton { prefix, guest_user: "alex".into() };
    let install = f.store.register(f.target).unwrap();
    let view = install.status(&Snapshot::capture()).unwrap().view;
    assert_eq!(view.library, r"G:\library");
    assert_eq!(view.client, r"G:\ゲーム folder\Backline-Example.exe");
    symlink("missing", f.slot).unwrap();
    assert!(matches!(install.plan(ensure("demo-1")), Err(Error::UnsafePath(_))));
}

#[test]
fn replacing_a_library_invalidates_approval_but_preserves_removal() {
    let f = fixture();
    let plan = f.install.plan(ensure("demo-1")).unwrap();
    let previous = f.target.library.with_file_name("previous");
    fs::rename(&f.target.library, &previous).unwrap();
    fs::create_dir(&f.target.library).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    assert!(!f.slot.exists());
    fs::remove_dir(&f.target.library).unwrap();
    fs::rename(previous, &f.target.library).unwrap();
    plan.apply(&f.install).unwrap();
    let reservation = f.install.prepare_current("demo-1").unwrap();
    fs::rename(&f.target.library, f.target.library.with_file_name("moved")).unwrap();
    fs::create_dir(&f.target.library).unwrap();
    assert!(matches!(f.install.begin_dispatch(&reservation.token), Err(Error::Stale)));
    f.install.cancel(&reservation.token).unwrap();
    apply(&f.install, Intent::Remove);
}

#[test]
fn oversized_occupant_is_refused_before_hashing() {
    let f = fixture();
    fs::File::create_new(&f.slot).unwrap().set_len(512 * 1024 * 1024 + 1).unwrap();
    assert!(matches!(f.install.inspect(), Err(Error::Release(_))));
}

#[cfg(unix)]
#[test]
fn a_mapped_client_alone_cannot_authorize_the_default_wrapper() {
    use std::os::unix::fs::symlink;
    if std::env::var_os("BACKLINE_TEST_PREFIX").is_none() {
        let home = tempfile::tempdir().unwrap();
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "a_mapped_client_alone_cannot_authorize_the_default_wrapper"])
            .env("BACKLINE_TEST_PREFIX", "1").env("XDG_STATE_HOME", home.path()).env("XDG_DATA_HOME", home.path())
            .status().unwrap();
        assert!(result.success());
        return;
    }
    let mut f = fixture();
    f.store = Deployment::open_user().unwrap();
    let root = f._scratch.path();
    let prefix = root.join("pfx");
    let game = root.join("title");
    let binaries = game.join("Client/Binaries/Win64");
    fs::create_dir_all(&binaries).unwrap();
    fs::write(game.join("Wuthering Waves.exe"), "starter").unwrap();
    fs::write(binaries.join("Client-Win64-Shipping.exe"), "client").unwrap();
    for folder in ["Roaming", "Local"] {
        fs::create_dir_all(prefix.join("drive_c/users/user/AppData").join(folder)).unwrap();
    }
    fs::create_dir(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    symlink(&binaries, prefix.join("dosdevices/b:")).unwrap();
    symlink(&f.target.library, prefix.join("dosdevices/l:")).unwrap();
    let selection = Target {
        game: Game::Wuwa, root: game.clone(), library: f.target.library,
        environment: Environment::Proton { prefix: prefix.clone(), guest_user: "user".into() },
        placement: Placement::GameLocal,
    };
    assert!(f.store.register(selection.clone()).is_err());
    symlink(&game, prefix.join("dosdevices/g:")).unwrap();
    let registered = f.store.register(selection).unwrap();
    let status = registered.status(&Snapshot::capture()).unwrap();
    assert_eq!(status.view.root, r"G:\");
    assert_eq!(status.view.starter, r"G:\Wuthering Waves.exe");
    assert_eq!(status.requirements.graphics[0], "-dx12");
    assert!(status.requirements.tiers.contains(&"-krqlv=hd"));
}

#[test]
fn shared_readers_exclude_writers_and_pending_starts() {
    let f = fixture();
    apply(&f.install, ensure("demo-1"));
    let change = f.install.plan(ensure("demo-2")).unwrap();
    let first = f.install.read_guard().unwrap();
    let second = f.store.target(f.install.id()).unwrap().read_guard().unwrap();
    first.check().unwrap();
    assert!(matches!(change.apply(&f.install), Err(Error::Busy)));
    assert!(matches!(f.install.prepare_current("demo-1"), Err(Error::Busy)));
    drop(first);
    assert!(matches!(f.install.unregister(), Err(Error::Busy)));
    drop(second);
    let hold = f.install.prepare_current("demo-1").unwrap();
    assert!(matches!(f.install.read_guard(), Err(Error::Held(Activity::Prepared))));
    assert!(matches!(f.store.discovery_guard(Game::Example), Err(Error::Held(Activity::Prepared))));
    f.install.cancel(&hold.token).unwrap();
    change.apply(&f.install).unwrap();
}

#[cfg(unix)]
#[test]
fn two_prefixes_share_a_receipt_and_require_joint_approval() {
    for placement in [Placement::GameLocal, Placement::ManagedExternal] {
        shared(placement);
    }
}

#[cfg(unix)]
fn shared(placement: Placement) {
    use std::os::unix::fs::symlink;
    let f = with_placement(placement);
    f.install.unregister().unwrap();
    let selection = |folder: &str| {
        let prefix = f._scratch.path().join(folder);
        for name in ["Roaming", "Local"] {
            fs::create_dir_all(prefix.join("drive_c/users/user/AppData").join(name)).unwrap();
        }
        fs::create_dir(prefix.join("dosdevices")).unwrap();
        symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
        symlink(f._scratch.path(), prefix.join("dosdevices/g:")).unwrap();
        let environment = Environment::Proton { prefix, guest_user: "user".into() };
        Target { environment, ..f.target.clone() }
    };
    let a = f.store.register(selection("steam")).unwrap();
    let before = a.plan(ensure("demo-1")).unwrap();
    let other = selection("umu");
    if placement == Placement::ManagedExternal {
        assert!(a.attach(Target { placement: Placement::GameLocal, ..other.clone() }).is_err());
    }
    let b = a.attach(other.clone()).unwrap();
    assert_eq!(b.id(), f.store.register(other.clone()).unwrap().id());
    let alias = f._scratch.path().join("alias");
    symlink(&other.root, &alias).unwrap();
    {
        let physical = f.store.lookup_guarded(Game::Example, &alias).unwrap();
        let binding = b.read_guard().unwrap().registration().unwrap();
        assert_eq!(binding.target, other);
        assert_eq!(binding.id, b.id());
        assert_eq!(physical.bindings(), binding.bindings);
        assert_eq!(physical.bindings().len(), 2);
        assert_eq!(physical.directory_identity(), Some(binding.directory_identity));
        assert!(matches!(a.unregister(), Err(Error::Busy)));
    }
    assert!(matches!(before.apply(&a), Err(Error::Stale)));
    apply(&b, ensure("demo-1"));
    assert_eq!(a.status(&Snapshot::capture()).unwrap().bindings.len(), 2);
    assert!(!b.plan(Intent::Remove).unwrap().ready());
    if placement == Placement::ManagedExternal {
        let hold = a.prepare_activation("demo-1", &Default::default()).unwrap();
        assert!(hold.activation.unwrap().guest_directory.to_ascii_lowercase().starts_with("g:"));
        a.cancel(&hold.token).unwrap();
    }
    a.unregister().unwrap();
    assert!(f.store.target(a.id()).is_err());
    apply(&b, Intent::Remove);
    b.unregister().unwrap();
}

#[test]
fn acquisition_and_commit_cancellation_are_resumable() {
    let f = fixture();
    let store = Deployment::open(f._scratch.path().join("fresh")).unwrap();
    let missing = || store.source(Game::Example).missing("demo-1").unwrap();
    assert_eq!(missing().len(), 1);
    let result = store.source(Game::Example).stage_with_progress("demo-1", &f.state, |_| false);
    assert!(matches!(result, Err(Error::Cancelled)));
    store.source(Game::Example).stage("demo-1", &f.state).unwrap();
    assert!(missing().is_empty());
    let plan = f.install.plan(ensure("demo-1")).unwrap();
    let result = f.install.apply_with_progress(plan.intent.clone(), &plan.revision, |file| {
        assert_eq!((file.completed, file.total), (0, 1));
        false
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!f.slot.exists());
    plan.apply(&f.install).unwrap();
}

#[test]
fn eviction_observes_new_receipts_and_never_touches_exported_files() {
    let f = fixture();
    let preview = || f.store.source(Game::Example).eviction("demo-1").unwrap();
    let before = preview();
    assert_eq!(before.bytes, 6);
    let export = f.store.export(Game::Example, "demo-1").unwrap();
    apply(&f.install, ensure("demo-1"));
    assert!(matches!(f.store.source(Game::Example).evict("demo-1", &before.revision), Err(Error::Stale)));
    assert!(preview().objects.is_empty());
    apply(&f.install, Intent::Remove);
    f.store.source(Game::Example).evict("demo-1", &preview().revision).unwrap();
    assert_eq!(fs::read(export.join("backline-example.txt")).unwrap(), b"demo-1");
    assert_eq!(f.store.source(Game::Example).missing("demo-1").unwrap().len(), 1);
}
