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
fn zzz_enforces_direct_graphics_and_has_no_manual_play() {
    #[cfg(windows)]
    if spawned() {
        return;
    }
    let f = Fixture::new(Game::Zzz);
    let install = &f.install;
    let edit = install.settings(Edit::Paths).unwrap();
    install.configure(edit.edit, &edit.revision).unwrap();
    f.stage("1");
    f.commit(Intent::Install { release: "1".into() });
    assert!(matches!(install.review_external_play(&["-krqlv=sd".into()]), Err(Error::Blocked)));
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
fn manual_play_requires_game_local_placement() {
    if spawned() {
        return;
    }
    let f = Fixture::new(Game::Wuwa);
    let edit = f.install.settings(Edit::Paths).unwrap();
    f.install.configure(edit.edit, &edit.revision).unwrap();
    f.fresh();
    let args = options("-krqlv=sd");
    f.install.review_external_play(&args).unwrap();
    f.commit(Intent::Remove);
    let target = f.install.record().unwrap().target;
    f.install.unregister().unwrap();
    let managed = f.install.store.register(Target { placement: Placement::ManagedExternal, ..target }).unwrap();
    assert!(matches!(managed.preflight_external(&args), Err(Error::Blocked)));
    assert!(matches!(managed.review_external_play(&args), Err(Error::Blocked)));
}

#[cfg(windows)]
#[test]
fn manual_play() {
    if spawned() {
        return;
    }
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
    f.fresh();
    let current = install.review_external_play(&route.options).unwrap();
    assert_eq!(current.preflight, route);
    let hold = install.prepare_external_play(&current).unwrap();
    bundles("4.0.0", "3.9.9");
    assert!(install.begin_external_play(&hold.token, &route.options).is_err());
    install.cancel(&hold.token).unwrap();
    f.commit(Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[cfg(target_os = "linux")]
#[test]
fn proton_keeps_explicit_graphics_and_cannot_use_the_windows_route() {
    use crate::prelude::{Prefix, Umu};

    let f = installed();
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
    f.fresh();
    assert!(matches!(install.review_external_play(&["-krqlv=sd".into()]), Err(Error::Blocked)));
}

#[cfg(windows)]
#[path = "current_play.rs"]
mod current_play;

#[path = "host_play.rs"]
mod host_play;

#[path = "development.rs"]
mod development;
