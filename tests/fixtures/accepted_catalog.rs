// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn empty_read_creates_nothing_and_a_writer_blocks_observation() {
    #[cfg(target_os = "linux")]
    let _fork = crate::FIXTURE_FORK.read().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let store = Deployment::isolated(temp.path()).unwrap();
    assert!(store.accepted_catalog().unwrap().is_none());
    assert!(!store.base.join("lock").exists());
    let writer = store.lock().unwrap();
    assert!(matches!(store.accepted_catalog(), Err(Error::Busy)));
    drop(writer);
    assert!(store.accepted_catalog().unwrap().is_none());
    fs::write(store.base.join("accepted.json"), "null").unwrap();
    assert!(store.accepted_catalog().is_err());
}

#[test]
fn refusal_retains_exact_signed_bytes_across_reopen_and_rejects_replay() {
    let f = Fixture::new(Game::Wuwa);
    let store = &f.install.store;
    let dir = f.temp.path();
    let source = store.source(Game::Wuwa, Some(Standalone)).unwrap();
    fs::write(dir.join("index.toml.sig"), "00").unwrap();
    assert!(source.resolve("1", dir).is_err());
    assert!(store.accepted_catalog().unwrap().is_none());
    f.publish(&catalog(1));
    source.resolve("1", dir).unwrap();
    let text = catalog(2).replace("contracts =", "withdrawn = true\ncontracts =").replace('\n', "\r\n");
    f.publish(&text);
    let signature = format!("{}\r\n", hex::encode_upper(signer().sign(text.as_bytes()).as_ref()));
    fs::write(dir.join("index.toml.sig"), &signature).unwrap();
    assert!(source.resolve("1", dir).is_err());
    let reopened = Deployment::open(&store.base).unwrap();
    let current = reopened.accepted_catalog().unwrap().unwrap();
    assert_eq!(current.sequence(), 2);
    assert_eq!(current.digest(), files::hash(text.as_bytes()));
    assert_eq!(current.signed().0, text.as_bytes());
    assert_eq!(current.signed().1, signature);
    assert!(source.missing("1").is_err());
    assert!(source.stage("1", dir).is_err());
    for candidate in [catalog(1), catalog(2), catalog(3).replace("2099", "2000")] {
        f.publish(&candidate);
        assert!(source.resolve("1", dir).is_err());
        assert_eq!(store.accepted_catalog().unwrap().unwrap().signed().0, current.signed().0);
    }
    f.publish(&catalog(3));
    assert!(source.resolve("absent", dir).is_err());
    assert_eq!(store.accepted_catalog().unwrap().unwrap().sequence(), 3);
    f.publish("format = 1\nsequence = 4\nexpires = \"2099-12-31\"\n");
    assert!(source.resolve("1", dir).is_err());
    assert_eq!(store.accepted_catalog().unwrap().unwrap().sequence(), 4);
    assert!(source.missing("1").is_err());
}

#[test]
fn damaged_state_cannot_reset_the_floor_or_authorize_acquisition() {
    let f = Fixture::new(Game::Wuwa);
    let store = &f.install.store;
    let dir = f.temp.path();
    let source = store.source(Game::Wuwa, Some(Standalone)).unwrap();
    source.resolve("1", dir).unwrap();
    let path = store.base.join("accepted.json");
    let bytes = fs::read(&path).unwrap();
    let valid: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    f.publish(&catalog(2));
    let refused = || {
        assert!(store.accepted_catalog().is_err());
        assert!(source.missing("1").is_err());
        assert!(source.stage("1", dir).is_err());
        assert!(source.resolve("1", dir).is_err());
    };
    for (field, value) in [
        ("sequence", 0.into()), ("digest", "../outside".into()), ("signature", "00".into()),
        ("digest", "0".repeat(64).into()), ("unknown", 1.into()),
    ] {
        let mut bad = valid.clone();
        bad[field] = value;
        fs::write(&path, bad.to_string()).unwrap();
        refused();
        assert_eq!(fs::read_to_string(&path).unwrap(), bad.to_string());
    }
    // A valid signed object under the wrong digest must fail independently of the signature.
    fs::write(store.objects().join("0".repeat(64)), catalog(1)).unwrap();
    let mut renamed = valid;
    renamed["digest"] = "0".repeat(64).into();
    fs::write(&path, renamed.to_string()).unwrap();
    refused();
    fs::write(&path, bytes).unwrap();
    let object = f.cached(catalog(1).as_bytes());
    fs::write(&object, catalog(2)).unwrap();
    refused();
    fs::remove_file(&object).unwrap();
    refused();
}

#[test]
fn a_new_floor_blocks_reviewed_missing_and_stage_before_any_import() {
    let f = Fixture::new(Game::Wuwa);
    let store = &f.install.store;
    let dir = f.temp.path();
    let source = store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let selected = source.resolve("1", dir).unwrap();
    let floor = store.accepted_catalog().unwrap().unwrap();
    let bound = source.at_catalog(&floor);
    assert_eq!(selected.sequence(), floor.sequence());
    assert_eq!(selected, bound.resolve("1", dir).unwrap());
    assert_eq!(bound.missing("1").unwrap(), selected.artifacts());
    fs::write(dir.join("dxcompiler.dll"), COMPILER).unwrap();
    fs::write(dir.join(SCHEMA), package(SCHEMA, "1")).unwrap();
    fs::write(dir.join(RUNTIME), package(RUNTIME, "1")).unwrap();
    f.publish(&catalog(2));
    // A different game advanced the same store. Identical artifacts still need a new review.
    store.resolve(Game::Zzz, "1", dir).unwrap();
    assert!(matches!(bound.missing("1"), Err(Error::Stale)));
    let stage = bound.stage_with_progress("1", dir, |_| panic!("started a stale import"));
    assert!(matches!(stage, Err(Error::Stale)));
    assert!(matches!(bound.stage("1", dir), Err(Error::Stale)));
    assert!(!f.cached(COMPILER).exists());
    let new = store.accepted_catalog().unwrap().unwrap();
    let refreshed = source.at_catalog(&new);
    let selected = refreshed.resolve("1", dir).unwrap();
    assert_eq!(refreshed.stage("1", dir).unwrap(), selected);
    assert!(refreshed.missing("1").unwrap().is_empty());
    f.publish(&catalog(3));
    assert!(matches!(refreshed.resolve("1", dir), Err(Error::Stale)));
    assert_eq!(store.accepted_catalog().unwrap().unwrap().sequence(), 3);
}

#[test]
fn the_same_sequence_in_another_store_must_also_match_the_digest() {
    let f = Fixture::new(Game::Zzz);
    let source = f.install.store.source(Game::Zzz, Some(Standalone)).unwrap();
    let dir = f.temp.path();
    source.resolve("1", dir).unwrap();
    let other = Deployment::isolated(&dir.join("other")).unwrap();
    f.publish(&(catalog(1) + "# same rows, different signed bytes\n"));
    other.resolve(Game::Zzz, "1", dir).unwrap();
    let different = other.accepted_catalog().unwrap().unwrap();
    let bound = source.at_catalog(&different);
    assert!(matches!(bound.missing("1"), Err(Error::Stale)));
    assert!(matches!(bound.stage("1", dir), Err(Error::Stale)));
}

#[test]
fn expired_evidence_remains_visible_but_cannot_stage_or_be_replayed() {
    let f = Fixture::new(Game::Zzz);
    let store = &f.install.store;
    let dir = f.temp.path();
    // Model a previously accepted catalog after its expiry date.
    let old = catalog(7).replace("2099", "2000");
    let digest = files::hash(old.as_bytes());
    let accepted = crate::release::Accepted {
        sequence: 7, digest: digest.clone(), signature: hex::encode(signer().sign(old.as_bytes()).as_ref()),
    };
    fs::write(store.objects().join(&digest), &old).unwrap();
    files::save(&store.base, "accepted.json", &accepted).unwrap();
    let evidence = store.accepted_catalog().unwrap().unwrap();
    assert_eq!(evidence.signed().0, old.as_bytes());
    assert_eq!(evidence.sequence(), 7);
    assert!(store.stage(Game::Zzz, "1", dir).is_err());
    assert!(store.resolve(Game::Zzz, "1", dir).is_err());
    f.publish(&catalog(8));
    store.resolve(Game::Zzz, "1", dir).unwrap();
}

#[test]
fn signed_catalog_changes_revoke_approval_and_never_redirect_the_runtime() {
    let f = installed();
    let before = f.inventory();
    let plan = f.install.plan(Intent::Repair).unwrap();
    let source = f.install.store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let dir = f.temp.path();
    f.publish(&catalog(2));
    source.resolve("1", dir).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    for (i, (from, to)) in [
        (RUNTIME, "missing.dll"), ("settings = 3", "settings = 4"),
        ("windows-x86_64", "linux-x86_64"), ("contracts =", "withdrawn = true\ncontracts ="),
        (SCHEMA, "different.json"),
        (&files::hash(package(RUNTIME, "1").as_bytes()), files::hash(package(STUB, "1").as_bytes()).as_str()),
    ].into_iter().enumerate() {
        f.publish(&catalog(i as u64 + 3).replace(from, to));
        assert!(source.resolve("1", dir).is_err());
        f.blocked(Intent::Repair);
        assert!(plan.apply(&f.install).is_err());
        assert_eq!(f.inventory(), before);
    }
    f.publish(&catalog(1));
    assert!(source.resolve("1", dir).is_err());
    f.commit(Intent::Remove);
}

#[test]
fn invalid_downloads_and_untrusted_catalogs_never_stage() {
    let f = Fixture::new(Game::Wuwa);
    let source = f.install.store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let dir = f.temp.path();
    fs::write(dir.join("index.toml.sig"), "00").unwrap();
    assert!(source.resolve("1", dir).is_err());
    f.publish(&catalog(1).replace("2099", "2000"));
    assert!(source.resolve("1", dir).is_err());
    f.publish(&catalog(1));
    source.resolve("1", dir).unwrap();
    fs::write(dir.join("dxcompiler.dll"), COMPILER).unwrap();
    fs::write(dir.join(SCHEMA), package(SCHEMA, "1")).unwrap();
    assert!(source.stage("1", dir).is_err());
    fs::write(dir.join(RUNTIME), "damaged").unwrap();
    assert!(source.stage("1", dir).is_err());
    let missing = source.missing("1").unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].name, RUNTIME);
    f.blocked(Intent::Install { layout: Standalone, release: "1".into() });
}
