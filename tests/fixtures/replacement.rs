// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::DirectoryState;

fn install() -> Intent {
    Intent::Install { release: "1".into() }
}

fn replace(f: &Fixture) -> PathBuf {
    let moved = f.bin.with_file_name("previous");
    fs::rename(&f.bin, &moved).unwrap();
    fs::create_dir(&f.bin).unwrap();
    fs::write(f.bin.join(f.game.images()[1]), b"new client").unwrap();
    fs::write(f.bin.join("dxgi.dll"), b"foreign").unwrap();
    moved
}

#[test]
fn quarantine_keeps_every_reference_and_requires_a_new_registration_review() {
    let f = installed();
    let original = f.inventory();
    let target = f.install.record().unwrap().target;
    #[cfg(unix)]
    {
        let mut shared = target.clone();
        shared.environment = prefix(f.temp.path(), "other");
        f.install.attach(shared).unwrap();
    }
    let store = &f.install.store;
    let moved = replace(&f);
    let replacement = f.inventory();
    assert!(matches!(f.install.registration_status(&Snapshot::capture()), Err(Error::Stale)));
    let plan = f.install.retirement().unwrap();
    assert_eq!(plan.state, DirectoryState::Replaced);
    assert_eq!(plan.files.len(), 3);
    assert_eq!(plan.originals["dxcompiler.dll"], files::hash(b"original"));
    assert_eq!(plan.bindings.len(), if cfg!(unix) { 2 } else { 1 });
    assert!(plan.ready);
    assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
    assert!(matches!(f.install.retire("wrong"), Err(Error::Stale)));
    assert!(f.install.unregister().is_err());
    let saved = f.cached(b"original");
    fs::write(&saved, b"damaged").unwrap();
    assert!(!f.install.retirement().unwrap().ready);
    assert!(matches!(f.install.retire(&plan.revision), Err(Error::Stale)));
    fs::write(saved, b"original").unwrap();
    let hold = store.base.join("wuwa-start.json");
    fs::write(&hold, r#"{"state":"sent","target":"busy","session":"pending","seen":false}"#).unwrap();
    assert!(!f.install.retirement().unwrap().ready);
    assert!(f.install.retire(&plan.revision).is_err());
    fs::remove_file(hold).unwrap();
    let alternate = f.bin.with_file_name("replacement");
    fs::rename(&f.bin, &alternate).unwrap();
    assert_eq!(f.install.retirement().unwrap().state, DirectoryState::Missing);
    fs::rename(&moved, &f.bin).unwrap();
    assert!(matches!(f.install.retire(&plan.revision), Err(Error::Stale)));
    fs::rename(&f.bin, &moved).unwrap();
    fs::rename(&alternate, &f.bin).unwrap();
    f.install.retire(&plan.revision).unwrap();
    let reopened = Deployment::isolated(f.temp.path()).unwrap().target(f.install.id()).unwrap();
    reopened.retire(&plan.revision).unwrap();
    assert!(matches!(reopened.registration_status(&Snapshot::capture()), Err(Error::Quarantined)));
    assert!(matches!(reopened.plan(Intent::Remove), Err(Error::Quarantined)));
    assert!(store.source(f.game).eviction("1").unwrap().objects.is_empty());
    assert_eq!(f.inventory(), replacement);
    assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
    let review = store.review_registration(&target).unwrap();
    assert_eq!(review.prior_bindings, plan.bindings);
    fs::rename(&f.bin, &alternate).unwrap();
    fs::rename(&moved, &f.bin).unwrap();
    assert!(matches!(store.register(target.clone()), Err(Error::Quarantined)));
    assert!(store.register_reviewed(target.clone(), &review.revision).is_err());
    assert_eq!(f.inventory(), original);
    let restore = reopened.retirement().unwrap();
    assert!(restore.can_reactivate);
    reopened.reactivate(&restore.revision).unwrap();
    f.check("1");
    fs::rename(&f.bin, &moved).unwrap();
    fs::rename(&alternate, &f.bin).unwrap();
    let plan = f.install.retirement().unwrap();
    f.install.retire(&plan.revision).unwrap();
    let review = store.review_registration(&target).unwrap();
    let fresh = store.register_reviewed(target, &review.revision).unwrap();
    assert_ne!(fresh.id(), f.install.id());
    assert_eq!(fresh.inspect().unwrap().layout, None);
    assert_eq!(f.inventory(), replacement);
}

#[test]
fn empty_registration_can_be_retired_and_moving_the_replacement_does_not_skip_review() {
    let f = Fixture::new(Game::Wuwa);
    let mut target = f.install.record().unwrap().target;
    replace(&f);
    let review = f.install.retirement().unwrap();
    f.install.retire(&review.revision).unwrap();
    let moved = target.root.with_file_name("new-root");
    fs::rename(&target.root, &moved).unwrap();
    target.root = moved;
    assert!(matches!(f.install.store.register(target), Err(Error::Replacement)));
}

#[test]
fn journal_publication_failure_leaves_the_original_registration_and_bytes_intact() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage("1");
    let plan = f.install.plan(install()).unwrap();
    let state = f.install.store.base.join(format!("{}.json", f.install.key()));
    let blocked = state.with_extension("prior");
    let result = f.install.apply_with_progress(install(), &plan.revision, |p| {
        if p.completed == 0 {
            fs::rename(&state, &blocked).unwrap();
            fs::create_dir(&state).unwrap();
        }
        true
    });
    fs::remove_dir(&state).unwrap();
    fs::rename(&blocked, state).unwrap();
    assert!(result.is_err());
    assert_eq!(f.inventory(), initial);
    assert!(f.status().release.is_none());
}

#[cfg(unix)]
#[test]
fn links_in_place_of_the_client_directory_are_not_replacements() {
    let f = Fixture::new(Game::Wuwa);
    let moved = f.bin.with_file_name("old");
    fs::rename(&f.bin, &moved).unwrap();
    std::os::unix::fs::symlink(&moved, &f.bin).unwrap();
    let review = f.install.retirement().unwrap();
    assert_eq!(review.state, DirectoryState::Inaccessible);
    assert!(!review.ready);
}

#[test]
fn signed_games_require_one_store_and_review_a_replaced_directory() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.fresh();
        let target = f.install.record().unwrap().target;
        let other = Deployment::open(f.temp.path().join("other-store")).unwrap();
        assert!(matches!(other.register(target.clone()), Err(Error::SharedStoreRequired)));
        assert!(matches!(other.discovery_guard(game), Err(Error::SharedStoreRequired)));
        let store = &f.install.store;
        let receipt = format!("{}.json", f.install.key());
        let bytes = fs::read(store.base.join(&receipt)).unwrap();
        fs::write(other.base.join(&receipt), &bytes).unwrap();
        let private = other.target(f.install.id()).unwrap();
        assert!(matches!(private.read_guard(), Err(Error::SharedStoreRequired)));
        assert!(matches!(private.review(Intent::Remove), Err(Error::SharedStoreRequired)));
        assert!(matches!(private.apply(Intent::Remove, ""), Err(Error::SharedStoreRequired)));
        assert_eq!(fs::read(other.base.join(receipt)).unwrap(), bytes);
        let moved = replace(&f);
        let replacement = f.inventory();
        assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
        assert!(f.install.unregister().is_err());
        let plan = f.install.retirement().unwrap();
        assert!(plan.ready);
        assert_eq!(plan.originals["dxcompiler.dll"], files::hash(b"original"));
        f.install.retire(&plan.revision).unwrap();
        assert!(matches!(store.register(target.clone()), Err(Error::Replacement)));
        assert_eq!(store.review_registration(&target).unwrap().prior_bindings, plan.bindings);
        assert_eq!(f.inventory(), replacement);
        assert_eq!(fs::read(moved.join("dxcompiler.dll")).unwrap(), COMPILER);
        assert_eq!(fs::read(f.cached(b"original")).unwrap(), b"original");
    }
}

#[test]
fn guarded_lookup_distinguishes_a_missing_nested_directory() {
    let f = Fixture::new(Game::Wuwa);
    let parent = f.install.store.lookup_guarded(f.game, f.temp.path()).unwrap();
    assert!(parent.directory_identity().is_none());
}

#[cfg(unix)]
#[test]
fn nested_link_to_a_matching_client_cannot_be_treated_as_a_missing_directory() {
    let f = Fixture::new(Game::Wuwa);
    let path = f.temp.path().join("outer");
    let outer = &path;
    let real = outer.join("Real/Client/Binaries/Win64");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join("Client-Win64-Shipping.exe"), b"fixture").unwrap();
    fs::write(outer.join("Wuthering Waves.exe"), b"fixture").unwrap();
    std::os::unix::fs::symlink("Real/Client", outer.join("Client")).unwrap();
    let layout = Game::Wuwa.description().unwrap();
    assert!(layout.at(outer).is_ok());
    assert!(matches!(f.install.store.lookup_guarded(Game::Wuwa, outer), Err(Error::UnsafePath(_))));
}

#[test]
fn a_renamed_game_and_a_moved_library_keep_their_receipt_even_with_a_change_under_way() {
    let f = installed();
    let store = &f.install.store;
    let mut target = f.install.record().unwrap().target;
    assert_eq!(store.rebind(&target).unwrap().unwrap().id(), f.install.id());
    f.stage("2");
    let update = Intent::Ensure { release: "2".into() };
    super::interruption::interrupt_first_write(&f, &f.install.plan(update).unwrap());
    let (root, library) = (target.root.with_file_name("renamed"), target.library.with_file_name("moved-library"));
    fs::rename(&target.root, &root).unwrap();
    fs::rename(&target.library, &library).unwrap();
    assert!(f.install.registration_status(&Snapshot::capture()).is_err());
    (target.root, target.library) = (root, library);
    assert_eq!(store.bound(&target).unwrap().as_deref(), Some(f.install.id()));
    let moved = store.rebind(&target).unwrap().unwrap();
    assert_eq!(moved.id(), f.install.id());
    assert!(moved.record().unwrap().pending.is_some());
    moved.recover().unwrap();
    assert_eq!(moved.registration_status(&Snapshot::capture()).unwrap().1.release.as_deref(), Some("1"));
    assert!(!store.forget_gone(moved.id()).unwrap());

    let mut other = target.clone();
    other.root = f.temp.path().join("another");
    let bin = other.root.join(f.game.directory());
    fs::create_dir_all(&bin).unwrap();
    for (folder, image) in [&other.root, &bin].into_iter().zip(f.game.images()) {
        fs::write(folder.join(image), b"game").unwrap();
    }
    assert!(store.bound(&other).unwrap().is_none() && store.rebind(&other).unwrap().is_none());
}

#[test]
fn a_game_that_is_gone_or_installed_again_is_let_go_and_can_be_registered() {
    for again in [false, true] {
        let f = installed();
        let target = f.install.record().unwrap().target;
        if again { replace(&f); } else { fs::remove_dir_all(&target.root).unwrap(); }
        let store = &f.install.store;
        assert!(store.forget_gone(f.install.id()).unwrap() && store.forget_gone(f.install.id()).unwrap());
        assert!(f.install.record().is_err());
        assert_eq!(store.register(target).is_ok(), again);
    }
}
