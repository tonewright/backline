// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Public consumer tests in disposable installations.

use std::{fs, path::PathBuf};

use overtone_deploy::{Action, Activity, Deployment, Environment, Error, Game, Installation, Intent, Placement, Snapshot, Target};

struct Fixture {
    _scratch: tempfile::TempDir,
    state: PathBuf,
    target: Target,
    store: Deployment,
    install: Installation,
    slot: PathBuf,
}

fn fixture() -> Fixture {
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
        placement: Placement::GameLocal, environment: Environment::Windows,
    };
    let install = store.register(target.clone()).unwrap();
    for release in ["demo-1", "demo-2"] {
        store.stage(Game::Example, release, scratch.path()).unwrap();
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
    assert!(!blocked.ready());
    assert!(matches!(f.install.apply(blocked.intent, &blocked.revision), Err(Error::Blocked)));
    assert_eq!(fs::read(f.slot).unwrap(), b"foreign");
}

#[test]
fn edited_managed_files_are_left_alone() {
    let f = fixture();
    apply(&f.install, ensure("demo-1"));
    fs::write(&f.slot, "demo-X").unwrap();
    assert!(f.install.inspect().unwrap().slots[0].drifted);
    for intent in [Intent::Remove, Intent::Repair] {
        assert!(!f.install.plan(intent).unwrap().ready());
    }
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
    assert_eq!(f.install.observe(&sent.session).unwrap(), Activity::Unknown);
    assert!(reopened.reconcile_cancelled(&status.hold_revision.unwrap()).is_err());
    let sent = reopened.status(&Snapshot::capture()).unwrap().hold_revision.unwrap();
    reopened.reconcile_cancelled(&sent).unwrap();
    let next = f.install.prepare_current("demo-1").unwrap();
    f.install.cancel(&next.token).unwrap();
    assert!(f.install.begin_dispatch(&next.token).is_err());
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
