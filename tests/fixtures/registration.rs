// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hold one process's real file locks until the other process returns. No timed races.

use std::{fs, path::Path, process::Command};

use super::*;
use crate::Game;

const CHILD: &str = "BACKLINE_LOCK_TEST_CHILD";

#[test]
fn contender() {
    let Some(mode) = std::env::var_os(CHILD) else { return };
    let base = std::path::PathBuf::from(std::env::var_os("BACKLINE_TEST_DIR").unwrap());
    let target: Target = serde_json::from_slice(&fs::read(base.join("target.json")).unwrap()).unwrap();
    if mode == "writer" {
        let path = fs::read_to_string(base.join("writer.lock.path")).unwrap();
        let lock = fs::OpenOptions::new().read(true).write(true).open(path).unwrap();
        assert!(matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock)));
    } else {
        let store = Deployment::open_user().unwrap();
        assert_eq!(store.base, base.join("backline").canonicalize().unwrap());
        assert!(matches!(store.register(target), Err(Error::Busy)));
    }
}

fn compete(home: &Path, mode: &str) {
    let result = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "registration::tests::contender"])
        .env(CHILD, mode).env("HOME", home).env("USERPROFILE", home).env("LOCALAPPDATA", home)
        .env("XDG_DATA_HOME", home).env("XDG_STATE_HOME", home).env("OVERTONE_HOME", home.join("separate"))
        .env("BACKLINE_TEST_DIR", home).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
}

#[test]
fn writer_and_registration_exclude_each_other_even_before_the_store_exists() {
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.write().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let root = home.join("game");
    let library = home.join("library");
    let game = Game::Wuwa;
    let client = root.join(game.directory());
    fs::create_dir_all(&client).unwrap();
    fs::create_dir(&library).unwrap();
    fs::write(root.join(game.images()[0]), b"starter").unwrap();
    fs::write(client.join(game.images()[1]), b"client").unwrap();
    #[cfg(windows)]
    let environment = crate::Environment::Windows;
    #[cfg(unix)]
    let environment = crate::one_way::prefix(home, "prefix");
    let selection = Target { root, library, game, environment, placement: crate::Placement::GameLocal };
    fs::write(home.join("target.json"), serde_json::to_vec(&selection).unwrap()).unwrap();
    let key = files::fingerprint(&selection.destination().unwrap().1).unwrap();
    let folder = home.join(if cfg!(windows) { "Overtone" } else { "overtone" }).join("handoffs");
    fs::create_dir_all(&folder).unwrap();
    let lock = folder.join(format!("{key}.lock"));
    fs::write(home.join("writer.lock.path"), lock.to_str().unwrap()).unwrap();
    let first = fs::File::create_new(lock).unwrap();
    first.try_lock().unwrap();
    assert!(!home.join("backline").exists());
    compete(home, "register");
    let store = Deployment::isolated(home).unwrap();
    assert!(Record::load(&store, &key).unwrap().is_none());
    drop(first);

    let held = store.selection(&selection).unwrap();
    compete(home, "writer");
    compete(home, "register");
    assert!(Record::load(&store, &key).unwrap().is_none());
    drop(held);
    let installed = store.register(selection.clone()).unwrap();
    let mut alias = selection.clone();
    alias.root = alias.root.join("../game");
    assert_eq!(alias.destination().unwrap().1, selection.destination().unwrap().1);
    assert!(matches!(store.register(alias), Err(Error::Setup(_))));
    assert_eq!(store.lookup_guarded(game, &selection.root).unwrap().bindings(), &[installed.id()]);
    let same = store.register(selection.clone()).unwrap();
    assert_eq!(same.id(), installed.id());
    let held = store.selection(&selection).unwrap();
    compete(home, "writer");
    drop(held);
    let current = installed.record().unwrap();
    let mut different = installed.record().unwrap();
    different.epoch = files::token().unwrap();
    assert!(matches!(installed.undo_registration(&different), Err(Error::RegistrationUncertain)));
    assert!(installed.record().is_ok());
    installed.undo_registration(&current).unwrap();
    assert!(Record::load(&store, &key).unwrap().is_none());
    let hidden = Deployment::open(home.join("invisible")).unwrap();
    assert!(matches!(hidden.register(selection), Err(Error::SharedStoreRequired)));
}
