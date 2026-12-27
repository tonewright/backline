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
            let local = game == Game::Wuwa && placement == Placement::GameLocal;
            target.environment = Environment::Windows;
            assert_eq!(target.supports_replacement_review(), local);
            assert_eq!(target.supports_external_trial(), local);
            assert_eq!(target.supports_external_current(), local);
            target.environment = Environment::Proton { prefix: PathBuf::new(), guest_user: "user".into() };
            assert_eq!(target.supports_replacement_review(), local);
            assert!(!target.supports_external_trial());
            assert!(!target.supports_external_current());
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
fn missing_client_directory_is_distinct_from_an_invalid_receipt() {
    let f = fixture();
    assert!(matches!(f.store.lookup_guarded(Game::Example, "."), Err(Error::Setup(_))));
    let parent = f.store.lookup_guarded(Game::Wuwa, &f.target.root).unwrap();
    assert!(parent.directory_identity().is_none());
    drop(parent);
    fs::write(f.state.join(format!("{}.json", &f.install.id()[..64])), b"invalid").unwrap();
    assert!(matches!(f.store.lookup_guarded(Game::Example, &f.target.root), Err(Error::Record)));
}

#[cfg(unix)]
#[test]
fn nested_link_to_a_matching_client_cannot_be_treated_as_a_missing_directory() {
    let f = fixture();
    let outer = &f.target.root;
    let real = outer.join("Real/Client/Binaries/Win64");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join("Client-Win64-Shipping.exe"), b"fixture").unwrap();
    fs::write(outer.join("Wuthering Waves.exe"), b"fixture").unwrap();
    std::os::unix::fs::symlink("Real/Client", outer.join("Client")).unwrap();
    let layout = Game::Wuwa.description().unwrap();
    assert!(layout.at(outer).is_ok());
    assert!(f.store.lookup_guarded(Game::Wuwa, outer).is_err());
}
