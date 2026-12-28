// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use backline_deploy::prelude::Steam;

#[test]
fn discovery_hints_filter_sources_without_selecting_an_installation() {
    let wuwa = Game::Wuwa.discovery_hints().unwrap();
    let zzz = Game::Zzz.discovery_hints().unwrap();
    assert!(Game::Example.discovery_hints().is_none());
    assert!(wuwa.kuro && !zzz.kuro);
    assert_eq!(wuwa.hoyoplay_id, None);
    assert_eq!(zzz.hoyoplay_id, Some("nap_global"));
    assert_eq!(wuwa.steam_folder, Some("Wuthering Waves"));
    assert_eq!(zzz.steam_folder, None);
    for name in ["", "WUTHERING", "游戏 zEnLeSs Zone", "wutherin", "Zenless Wuthering A", "Other"] {
        let lower = name.to_ascii_lowercase();
        assert_eq!(wuwa.matches_folder_name(name), lower.contains("wuthering"));
        assert_eq!(zzz.matches_folder_name(name), lower.contains("zenless"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let name = std::ffi::OsStr::from_bytes(b"\xffWuthering");
        assert!(wuwa.matches_folder_name(name));
        assert!(!zzz.matches_folder_name(name));
    }
}

#[test]
fn target_capabilities_require_the_correct_placement_and_environment() {
    let mut target = Target {
        game: Game::Wuwa, placement: Placement::GameLocal, environment: Environment::Windows,
        root: PathBuf::new(), library: PathBuf::new(),
    };
    for &game in Game::ALL {
        target.game = game;
        for placement in [Placement::GameLocal, Placement::ManagedExternal, Placement::PrefixOnly] {
            target.placement = placement;
            let local = game != Game::Example && placement == Placement::GameLocal;
            assert_eq!(game.supports_standalone(placement), local);
            target.environment = Environment::Windows;
            assert_eq!(target.supports_replacement_review(), local);
            assert_eq!(target.supports_external_play(), local && game == Game::Wuwa);
            target.environment = Environment::Proton { prefix: PathBuf::new(), guest_user: "user".into() };
            assert_eq!(target.supports_replacement_review(), local);
            assert!(!target.supports_external_play());
        }
    }
}

#[test]
fn unregistered_lookup_excludes_registration_without_selecting_a_binding() {
    let f = fixture();
    f.install.unregister().unwrap();
    let probe = f.store.lookup_guarded(Game::Example, &f.target.root).unwrap();
    let identity = probe.directory_identity().unwrap();
    assert!(probe.bindings().is_empty());
    assert!(matches!(f.store.register(f.target.clone()), Err(Error::Busy)));
    drop(probe);
    let install = f.store.register(f.target.clone()).unwrap();
    let read = install.read_guard().unwrap();
    let registered = read.registration().unwrap();
    assert_eq!(registered.directory_identity, identity);
    assert_eq!(registered.target, f.target);
    assert_eq!(registered.id, install.id());
    fs::rename(&f.target.library, f._scratch.path().join("old")).unwrap();
    fs::create_dir(&f.target.library).unwrap();
    assert!(matches!(read.registration(), Err(Error::Stale)));
}

#[test]
fn steam_survey_leases_the_registered_destination_and_retains_each_app() {
    let f = fixture();
    f.install.unregister().unwrap();
    let library = f._scratch.path().join("steam");
    let apps = library.join("steamapps");
    let root = apps.join("common/Game");
    fs::create_dir_all(root.parent().unwrap()).unwrap();
    fs::rename(&f.target.root, &root).unwrap();
    for id in [42, 43] {
        fs::write(apps.join(format!("appmanifest_{id}.acf")),
            format!(r#""AppState" {{ "appid" "{id}" "installdir" "Game" }}"#)).unwrap();
    }
    let install = f.store.register(Target { root, ..f.target }).unwrap();
    let plan = install.plan(ensure("demo-1")).unwrap();
    let game = Game::Example;
    let survey = f.store.discovery_guard(game).unwrap();
    let found = Steam::roots([library]).discover_guarded(&game.description().unwrap(), |root| {
        let guard = survey.lookup(root).map_err(std::io::Error::other)?;
        assert_eq!(guard.bindings(), &[install.id()]);
        assert!(matches!(plan.apply(&install), Err(Error::Busy)));
        Ok(guard)
    });
    assert!(found.problems().is_empty());
    assert_eq!(found.games().len(), 2);
    assert_ne!(found.games()[0].prefix_path(), found.games()[1].prefix_path());
    drop(survey);
    plan.apply(&install).unwrap();
}

#[test]
fn lookup_refuses_relative_paths_and_invalid_receipts() {
    let f = fixture();
    assert!(matches!(f.store.lookup_guarded(Game::Example, "."), Err(Error::Setup(_))));
    // The on-disk receipt name uses only the SHA-256 prefix of the binding ID.
    let key = &f.install.id()[..ring::digest::SHA256_OUTPUT_LEN * 2];
    fs::write(f.state.join(format!("{key}.json")), b"invalid").unwrap();
    assert!(matches!(f.store.lookup_guarded(Game::Example, &f.target.root), Err(Error::Record)));
}
