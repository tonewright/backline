// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use backline_deploy::{Conflict, GraphicsApi, GraphicsTool, LaunchProfile, Resource};

use super::*;

fn managed() -> Fixture {
    with_placement(Placement::ManagedExternal)
}

fn runtime(install: &Installation) -> String {
    install.status(&Snapshot::capture()).unwrap().runtime.unwrap().id
}

#[test]
fn shared_copies_survive_disable_rollback_and_uninstall() {
    let f = managed();
    assert!(matches!(f.install.review(ensure("demo-1")), Err(Error::Blocked)));
    apply(&f.install, ensure("demo-1"));
    let first = runtime(&f.install);
    let mut other = f.target.clone();
    other.root = f._scratch.path().join("another game");
    fs::create_dir(&other.root).unwrap();
    fs::write(other.root.join("Backline-Example.exe"), []).unwrap();
    let second = f.store.register(other).unwrap();
    apply(&second, ensure("demo-1"));
    assert_eq!(runtime(&second), first);
    apply(&second, Intent::Disable);
    assert!(second.prepare_activation("demo-1", &LaunchProfile::default()).is_err());
    assert!(!second.plan(Intent::Repair).unwrap().changed());
    apply(&f.install, ensure("demo-2"));
    assert!(f.store.collection(Game::Example).unwrap().removable.is_empty());
    assert!(f.store.source(Game::Example).eviction("demo-1").unwrap().objects.is_empty());
    apply(&second, Intent::Remove);
    let gc = f.store.collection(Game::Example).unwrap();
    assert!(gc.removable.contains_key(&first));
    apply(&f.install, ensure("demo-1"));
    assert_eq!(runtime(&f.install), first);
    assert!(matches!(f.store.collect(Game::Example, &gc.revision), Err(Error::Stale)));
    assert!(!f.slot.exists());
    fs::remove_dir_all(f.target.root).unwrap();
    apply(&f.install, Intent::Disable);
    apply(&f.install, Intent::Remove);
    f.install.unregister().unwrap();
    let gc = f.store.collection(Game::Example).unwrap();
    assert_eq!(gc.removable.len(), 2);
    f.store.collect(Game::Example, &gc.revision).unwrap();
    assert!(f.store.collection(Game::Example).unwrap().removable.is_empty());
}

#[test]
fn activation_is_single_use_and_binds_the_effective_profile() {
    let f = managed();
    let plan = f.install.plan(ensure("demo-1")).unwrap();
    assert!(f.install.prepare_start("demo-1", &plan.revision).is_err());
    plan.apply(&f.install).unwrap();
    assert!(f.install.prepare_current("demo-1").is_err());
    let mut profile = LaunchProfile::default();
    let hold = f.install.prepare_activation("demo-1", &profile).unwrap();
    let data = hold.activation.unwrap();
    assert_eq!(data.v, 1);
    assert_eq!(data.target, f.install.id());
    assert_eq!(fs::read(data.directory.join("backline-example.txt")).unwrap(), b"demo-1");
    assert!(f.install.begin_dispatch(&hold.token).is_err());
    assert!(f.store.collection(Game::Example).is_err());
    profile.arguments.push("--changed".into());
    assert!(matches!(f.install.begin_activation(&hold.token, &profile), Err(Error::Stale)));
    profile.arguments.clear();
    let sent = f.install.begin_activation(&hold.token, &profile).unwrap();
    assert!(f.install.begin_activation(&hold.token, &profile).is_err());
    assert_eq!(f.install.observe(&sent.session).unwrap(), Activity::Unknown);
    assert!(f.install.plan(Intent::Disable).is_err());
    let status = f.install.status(&Snapshot::capture()).unwrap();
    f.install.reconcile_cancelled(&status.hold_revision.unwrap()).unwrap();
}

#[test]
fn a_runner_continues_once_only_with_the_reviewed_presentation() {
    use backline_deploy::PresentationIdentity;
    let f = managed();
    apply(&f.install, ensure("demo-1"));
    let profile = LaunchProfile { arguments: vec!["--private".into()], tools: vec![] };
    let preview = f.install.read_guard().unwrap().preview_activation(&profile).unwrap();
    let identity = PresentationIdentity { v: 1, sha256: "ab".repeat(32) };
    for invalid in [
        PresentationIdentity { v: 2, ..identity.clone() },
        PresentationIdentity { v: 1, sha256: "X".repeat(64) },
    ] {
        assert!(f.install.prepare_bound_activation("demo-1", &profile, &invalid).is_err());
    }
    let hold = f.install.prepare_bound_activation("demo-1", &profile, &identity).unwrap();
    assert_eq!(preview, hold.activation.unwrap());
    let saved = fs::read_to_string(f.state.join("example-start.json")).unwrap();
    assert!(!saved.contains("--private"));
    let token = &hold.token;
    let reopened = Deployment::open(&f.state).unwrap().target(f.install.id()).unwrap();
    assert!(matches!(reopened.begin_activation(token, &profile), Err(Error::Stale)));
    let changed = PresentationIdentity { v: 1, sha256: "ab".repeat(31) + "ac" };
    assert!(matches!(reopened.begin_bound_activation(token, &profile, &changed), Err(Error::Stale)));
    assert!(matches!(reopened.begin_bound_activation(token, &LaunchProfile::default(), &identity), Err(Error::Stale)));
    let sent = reopened.begin_bound_activation(token, &profile, &identity).unwrap();
    assert!(matches!(f.install.begin_bound_activation(token, &profile, &identity), Err(Error::Stale)));
    assert_eq!(f.install.observe(&sent.session).unwrap(), Activity::Unknown);
}

#[test]
fn damaged_or_unexpected_files_invalidate_dispatch_and_are_preserved() {
    let f = managed();
    apply(&f.install, ensure("demo-1"));
    let profile = LaunchProfile::default();
    for file in ["backline-example.txt", "manifest.json", "unknown.dll"] {
        let hold = f.install.prepare_activation("demo-1", &profile).unwrap();
        let path = hold.activation.unwrap().directory.join(file);
        fs::write(&path, "foreign").unwrap();
        assert!(f.install.begin_activation(&hold.token, &profile).is_err());
        f.install.cancel(&hold.token).unwrap();
        let inspection = f.install.inspect().unwrap();
        assert!(inspection.slots.iter().any(|s| s.drifted) || !inspection.conflicts.is_empty());
        let damaged = runtime(&f.install);
        apply(&f.install, Intent::Repair);
        assert_ne!(runtime(&f.install), damaged);
        assert!(f.store.collection(Game::Example).unwrap().preserved.contains(&damaged));
        assert_eq!(fs::read(path).unwrap(), b"foreign");
    }
}

#[test]
fn interrupted_upgrade_leaves_last_selection_and_collectible_partial() {
    let f = managed();
    apply(&f.install, ensure("demo-1"));
    let first = runtime(&f.install);
    let plan = f.install.plan(ensure("demo-2")).unwrap();
    let result = f.install.apply_with_progress(plan.intent, &plan.revision, |_| false);
    assert!(matches!(result, Err(Error::Cancelled)));
    let store = Deployment::open(&f.state).unwrap();
    let reopened = store.target(f.install.id()).unwrap();
    reopened.recover().unwrap();
    assert_eq!(runtime(&reopened), first);
    let gc = store.collection(Game::Example).unwrap();
    let id = gc.removable.keys().next().unwrap();
    let dir = f.state.join(format!("runtime-{id}"));
    fs::write(dir.join(format!(".backline-{id}.tmp")), "partial").unwrap();
    assert!(matches!(store.collect(Game::Example, &gc.revision), Err(Error::Stale)));
    let gc = store.collection(Game::Example).unwrap();
    store.collect(Game::Example, &gc.revision).unwrap();
    assert!(!dir.exists());
    apply(&reopened, ensure("demo-2"));
}

#[test]
fn declared_api_slot_and_writer_conflicts_are_actionable() {
    let tool = |id: &str| GraphicsTool {
        id: id.into(), api: Some(GraphicsApi::D3d11), claims: vec![Resource::Dxgi, Resource::UserEngineIni],
    };
    let mut profile = LaunchProfile { arguments: vec![], tools: vec![tool("a"), tool("b")] };
    let conflicts = profile.conflicts(Game::Wuwa).unwrap();
    assert_eq!(conflicts.len(), 4);
    assert!(matches!(&conflicts[0], Conflict::GraphicsApi { owners, .. } if owners == &["runtime", "a"]));
    assert!(conflicts.contains(&Conflict::Exclusive {
        resource: Resource::UserEngineIni, owners: vec!["a".into(), "b".into()],
    }));
    let f = managed();
    apply(&f.install, ensure("demo-1"));
    assert!(matches!(f.install.prepare_activation("demo-1", &profile), Err(Error::Blocked)));
    profile.tools.push(tool("a"));
    assert!(profile.conflicts(Game::Example).is_err());
    for name in ["DXGI.DLL", "d3d11.dll", "version.dll", "winmm.dll", "winhttp.dll"] {
        let path = f.target.root.join(name);
        fs::write(&path, "foreign").unwrap();
        assert!(!f.install.plan(Intent::Repair).unwrap().ready());
        assert_eq!(fs::read(&path).unwrap(), b"foreign");
        fs::remove_file(path).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn external_registration_requires_a_guest_mapping_for_state() {
    use std::os::unix::fs::symlink;
    let mut f = managed();
    f.install.unregister().unwrap();
    let prefix = f._scratch.path().join("prefix");
    for folder in ["Roaming", "Local"] {
        fs::create_dir_all(prefix.join("drive_c/users/user/AppData").join(folder)).unwrap();
    }
    let drives = prefix.join("dosdevices");
    fs::create_dir(&drives).unwrap();
    symlink("../drive_c", drives.join("c:")).unwrap();
    symlink(&f.target.root, drives.join("g:")).unwrap();
    symlink(&f.target.library, drives.join("l:")).unwrap();
    f.target.environment = Environment::Proton { prefix, guest_user: "user".into() };
    assert!(f.store.register(f.target.clone()).is_err());
    symlink(&f.state, drives.join("s:")).unwrap();
    let install = f.store.register(f.target).unwrap();
    apply(&install, ensure("demo-1"));
    let profile = LaunchProfile::default();
    let hold = install.prepare_activation("demo-1", &profile).unwrap();
    fs::rename(drives.join("s:"), drives.join("t:")).unwrap();
    assert!(install.begin_activation(&hold.token, &profile).is_err());
    install.cancel(&hold.token).unwrap();
}
