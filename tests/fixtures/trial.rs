// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{Edit, prelude::Launch};
#[cfg(windows)]
use crate::GraphicsSelection;

#[cfg(windows)]
fn options(input: &str) -> Vec<String> {
    input.split_whitespace().map(str::to_owned).collect()
}

#[cfg(windows)]
fn isolated() -> PathBuf {
    const CHILD: &str = "BACKLINE_TRIAL_FIXTURE";
    let home = PathBuf::from(std::env::var_os(CHILD).unwrap());
    assert_eq!(std::env::var_os("OVERTONE_HOME").unwrap(), home);
    assert_eq!(home.parent().unwrap(), std::env::current_dir().unwrap());
    assert_eq!(home.file_name().unwrap(), "profile");
    home.join("Roaming/Overtone/settings.ini")
}

#[cfg(windows)]
fn spawned() -> bool {
    if std::env::var_os("BACKLINE_TRIAL_FIXTURE").is_some() {
        isolated();
        return false;
    }
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("profile");
    fs::create_dir_all(home.join("Roaming")).unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
        .current_dir(dir.path()).env("BACKLINE_TRIAL_FIXTURE", &home)
        .env("OVERTONE_HOME", &home).env("LOCALAPPDATA", &home).env("APPDATA", home.join("Roaming"))
        .output().unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    assert!(child.status.success() && stdout.contains("1 passed"), "{stdout}{}", String::from_utf8_lossy(&child.stderr));
    true
}

#[test]
fn zzz_enforces_direct_graphics_and_has_no_external_trial() {
    #[cfg(windows)]
    if spawned() {
        return;
    }
    let f = Fixture::new(Game::Zzz);
    let install = &f.install;
    let edit = install.settings(Edit::Paths).unwrap();
    install.configure(edit.edit, &edit.revision).unwrap();
    f.stage(Standalone, "1");
    f.commit(Intent::Install { layout: Standalone, release: "1".into() });
    assert!(matches!(install.review_external_current(&["-krqlv=sd".into()]), Err(Error::Blocked)));
    let args = ["-force-d3d12".into()];
    install.preflight(&args).unwrap();
    for options in [&[][..], &args[..], &["-krqlv=sd".into()]] {
        assert!(matches!(install.preflight_external(options), Err(Error::Blocked)));
    }
    let base = f.temp.path();
    let root = f.game.description().unwrap().at(base.join("game")).unwrap();
    #[cfg(windows)]
    let launch = Launch::windows(root);
    #[cfg(target_os = "linux")]
    let launch = {
        use crate::prelude::{Prefix, Umu};
        fs::write(base.join("proton"), "fixture").unwrap();
        Launch::umu(root, Prefix::open(base.join("pfx")).unwrap(), Umu::new("/bin/true", base))
    };
    let hold = install.prepare_current("1").unwrap();
    let begin = |command| install.begin_launch(&hold.token, command);
    assert!(matches!(begin(launch.clone()), Err(Error::Setup(_))));
    assert!(matches!(begin(launch.clone().arg("-force-d3d11")), Err(Error::Setup(_))));
    #[cfg(windows)]
    assert!(matches!(begin(launch.clone().windows_raw("-force-d3d12")), Err(Error::Setup(_))));
    drop(begin(launch.arg("-force-d3d12")).unwrap());
    install.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
}

#[cfg(windows)]
#[test]
fn trial_requires_game_local_placement_and_a_saved_rollback() {
    if spawned() {
        return;
    }
    let f = Fixture::new(Game::Wuwa);
    let edit = f.install.settings(Edit::Paths).unwrap();
    f.install.configure(edit.edit, &edit.revision).unwrap();
    f.fresh(Standalone);
    let args = options("-krqlv=sd");
    let review = f.install.preflight_external(&args).unwrap();
    assert!(matches!(f.install.prepare_external_trial("1", &review, "none"), Err(Error::Blocked)));
    f.commit(Intent::Remove);
    let target = f.install.record().unwrap().target;
    f.install.unregister().unwrap();
    let managed = f.install.store.register(Target { placement: Placement::ManagedExternal, ..target }).unwrap();
    assert!(matches!(managed.preflight_external(&args), Err(Error::Blocked)));
    assert!(matches!(managed.review_external_current(&args), Err(Error::Blocked)));
}

#[cfg(windows)]
#[test]
fn external_trial() {
    if spawned() {
        return;
    }
    let profile = isolated();
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    let install = &f.install;
    let root = f.temp.path().join("game");
    let listing = root.join("launcherDownloadConfig.json");
    let bundles = |hd: &str, uhd: &str| {
        let data = serde_json::json!({"bundles":{"HD":{"version":hd},"UHD":{"version":uhd}}});
        fs::write(&listing, data.to_string()).unwrap();
    };
    let review = |s: &str| install.preflight_external(&options(s));
    let implicit = "-krqlv=uhd";
    assert!(review("-krqlv=sd").is_err());
    let edit = install.settings(Edit::Paths).unwrap();
    install.configure(edit.edit, &edit.revision).unwrap();
    let original = fs::read(&profile).unwrap();
    assert_eq!(review("-krqlv=sd").unwrap().graphics, GraphicsSelection::ImplicitUnconfirmed);
    for invalid in ["", "-dx12", "-krqlv=hd -krqlv=sd", "-krqlv=sd -krqlv=sd", "-krqlv=auto"] {
        assert!(review(invalid).is_err());
    }
    for invalid in ["-dx11", "-d3d11", "-dx12 -d3d11", "-dx11 -d3d12", "-dx12 -d3d12",
                    "-dx12 -dx12", "-d3d12 -D3D12", "-dx13", "-vulkan", "-dx12=0", "DX12"] {
        assert!(review(&format!("{invalid} -krqlv=sd")).is_err(), "{invalid}");
    }
    assert!(review(implicit).is_err());
    for name in ["HD", "UHD"] {
        fs::create_dir_all(root.join("Client/Content").join(name)).unwrap();
    }
    assert!(review(implicit).is_err());
    for invalid in [
        "{", "{}", r#"{"bundles":{"HD":{"version":"4.0.0"}}}"#,
        r#"{"bundles":{"UHD":{"version":"3.0.0","version":"4.0.0"}}}"#,
        r#"{"bundles":{"HD":null,"UHD":{"version":"4.0.0"}}}"#,
        r#"{"bundles":{"UHD":["4.0.0"]}}"#,
        r#"{"bundles":[{"version":"4.0.0"},{"version":"4.0.0"}]}"#,
        r#"{"bundles":{"HD":{"version":"broken"},"UHD":{"version":"4.0.0"}}}"#,
    ] {
        fs::write(&listing, invalid).unwrap();
        assert!(review(implicit).is_err());
    }
    for bad in ["3.9.9", "4", "4.0", "four", "4.0.0.0"] {
        bundles("4.0.0", bad);
        assert!(review(implicit).is_err());
    }
    bundles("4.0.0", "4.0.0");
    assert!(review("-krqlv=hd").is_ok());
    assert!(install.preflight(&options(implicit)).is_err());
    let route = review(implicit).unwrap();
    assert_eq!(route.graphics, GraphicsSelection::ImplicitUnconfirmed);
    assert_eq!(route.options, [implicit]);
    let explicit = review("-krqlv=UHD -DX12").unwrap();
    assert_eq!(explicit.graphics, GraphicsSelection::ExplicitDx12);
    assert_ne!(explicit, review("-d3d12 -krqlv=uhd").unwrap());
    f.fresh(Proxy);
    f.stage(Standalone, "1");
    assert!(install.prepare_external_trial("1", &route, "no rollback").is_err());
    f.commit(MIGRATE);
    assert_eq!(route, review(implicit).unwrap());
    assert!(matches!(install.review_external_current(&route.options), Err(Error::Blocked)));
    let undo = install.plan(Intent::RollbackLayout).unwrap();
    let rollback = &undo.revision;
    let reserve = || install.prepare_external_trial("1", &route, rollback);
    assert!(install.prepare_external_trial("2", &route, rollback).is_err());
    assert!(install.prepare_external_trial("1", &route, "other").is_err());
    let mut fabricated = route.clone();
    fabricated.graphics = GraphicsSelection::ExplicitDx12;
    assert!(install.prepare_external_trial("1", &fabricated, rollback).is_err());
    let mut stale = route.clone();
    stale.revision = "0".repeat(64);
    assert!(matches!(install.prepare_external_trial("1", &stale, rollback), Err(Error::Stale)));
    let launch = || Launch::windows(f.game.description().unwrap().at(&root).unwrap()).arg(implicit);
    let spelled = install.prepare_external_trial("1", &explicit, rollback).unwrap();
    let alternate = options("-d3d12 -krqlv=uhd");
    assert!(install.begin_external_current(&spelled.token, &explicit.options).is_err());
    assert!(install.begin_external_trial(&spelled.token, &alternate).is_err());
    let sent = install.begin_external_trial(&spelled.token, &explicit.options).unwrap();
    assert_eq!(install.observe(&sent.session).unwrap(), Activity::Unknown);
    install.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
    let direct = install.prepare_current("1").unwrap();
    assert!(install.begin_launch(&direct.token, launch()).is_err());
    assert!(install.begin_external_trial(&direct.token, &route.options).is_err());
    let bound = install.begin_launch(&direct.token, launch().arg("-dx12")).unwrap();
    drop(bound);
    install.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();

    let changed = [original.as_slice(), b"Keep=1\r\n"].concat();
    fs::write(&profile, &changed).unwrap();
    assert_ne!(review(implicit).unwrap(), route);
    assert!(reserve().is_err());
    fs::write(&profile, &original).unwrap();
    bundles("4.0.1", "4.0.1");
    assert!(reserve().is_err());
    bundles("4.0.0", "4.0.0");
    let guard = install.read_guard().unwrap();
    assert!(matches!(reserve(), Err(Error::Busy)));
    drop(guard);
    let before = f.inventory();
    let first = reserve().unwrap();
    let token = &first.token;
    let dispatch = || install.begin_external_trial(token, &route.options);
    assert!(reserve().is_err());
    assert!(install.begin_dispatch(token).is_err());
    assert!(install.begin_activation(token, &crate::LaunchProfile::default()).is_err());
    assert!(install.begin_launch(token, launch().arg("-dx12")).is_err());
    assert!(install.begin_external_trial(token, &explicit.options).is_err());
    assert!(install.begin_external_trial(token, &options("-d3d11 -krqlv=uhd")).is_err());
    assert!(undo.apply(install).is_err());
    fs::write(&profile, &changed).unwrap();
    assert!(dispatch().is_err());
    fs::write(&profile, &original).unwrap();
    bundles("4.0.1", "4.0.1");
    assert!(dispatch().is_err());
    bundles("4.0.0", "4.0.0");
    let stub = f.cached(package(STUB, "1").as_bytes());
    fs::remove_file(&stub).unwrap();
    assert!(dispatch().is_err());
    fs::write(stub, package(STUB, "1")).unwrap();
    let tool = f.bin.join("dxgi.dll");
    fs::write(&tool, b"foreign").unwrap();
    assert!(dispatch().is_err());
    fs::remove_file(tool).unwrap();
    let moved = f.bin.with_file_name("previous");
    fs::rename(&f.bin, &moved).unwrap();
    fs::create_dir(&f.bin).unwrap();
    for (name, bytes) in &before {
        fs::write(f.bin.join(name), bytes).unwrap();
    }
    assert!(matches!(dispatch(), Err(Error::Stale)));
    fs::rename(&f.bin, f.bin.with_file_name("copy")).unwrap();
    fs::rename(moved, &f.bin).unwrap();
    assert_eq!(f.status().activity, Activity::Prepared);
    drop(dispatch().unwrap());
    assert!(dispatch().is_err());
    assert!(install.cancel(token).is_err());
    let hold = f.status().hold_revision.unwrap();
    assert_eq!(f.status().activity, Activity::Unknown);
    assert!(install.reconcile_cancelled("wrong").is_err());
    assert!(reserve().is_err());
    assert!(undo.apply(install).is_err());
    assert_eq!(f.inventory(), before);
    install.reconcile_cancelled(&hold).unwrap();

    let next = reserve().unwrap();
    let sent = install.begin_external_trial(&next.token, &route.options).unwrap();
    let poll = |image| install.observe_fixture(&sent.session, Snapshot::from_names([image])).unwrap();
    assert_eq!(install.observe(&sent.session).unwrap(), Activity::Unknown);
    assert_eq!(poll(f.game.images()[0]), Activity::Running);
    assert_eq!(poll("idle"), Activity::Unknown);
    assert_eq!(poll(f.game.images()[1]), Activity::Running);
    let unknown = Snapshot::failed(std::io::Error::other("uncertain"));
    assert_eq!(install.observe_fixture(&sent.session, unknown).unwrap(), Activity::Unknown);
    assert!(undo.apply(install).is_err());
    assert_eq!(poll("idle"), Activity::Idle);
    assert_eq!(f.inventory(), before);
    undo.apply(install).unwrap();
    f.check(Proxy, "1");
    f.commit(MIGRATE);
    assert!(reserve().is_err());
    let revision = install.plan(Intent::RollbackLayout).unwrap().revision;
    f.publish(&catalog(2).replace("contracts =", "withdrawn = true\ncontracts ="));
    assert!(install.store.resolve(f.game, "1", f.temp.path()).is_err());
    assert!(matches!(install.prepare_external_trial("1", &route, &revision), Err(Error::Release(_))));
    f.commit(Intent::Remove);
    assert_eq!(f.inventory(), initial);
}

#[cfg(target_os = "linux")]
#[test]
fn proton_keeps_explicit_graphics_and_cannot_use_the_windows_trial() {
    use crate::prelude::{Prefix, Umu};

    let f = proxy();
    let install = &f.install;
    let base = f.temp.path();
    let edit = install.settings(Edit::Paths).unwrap();
    install.configure(edit.edit, &edit.revision).unwrap();
    assert!(matches!(install.preflight_external(&["-krqlv=sd".into()]), Err(Error::Blocked)));
    let root = f.game.description().unwrap().at(base.join("game")).unwrap();
    let prefix = Prefix::open(base.join("pfx")).unwrap();
    fs::write(base.join("proton"), "fixture").unwrap();
    let route = Launch::umu(root, prefix, Umu::new("/bin/true", base)).arg("-krqlv=sd");
    let hold = install.prepare_current("1").unwrap();
    assert!(matches!(install.begin_launch(&hold.token, route.clone()), Err(Error::Setup(_))));
    drop(install.begin_launch(&hold.token, route.arg("-dx12")).unwrap());
    install.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
    f.commit(Intent::Remove);
    f.fresh(Standalone);
    assert!(matches!(install.review_external_current(&["-krqlv=sd".into()]), Err(Error::Blocked)));
}

#[cfg(windows)]
#[path = "current_play.rs"]
mod current_play;
