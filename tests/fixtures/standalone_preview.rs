// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Explicit Standalone inventories are independent of strict layout validation.

use super::*;
use crate::catalog::Slot;

fn install() -> Intent {
    Intent::Install { release: "1".into() }
}

#[test]
fn preview_tracks_install_ensure_repair_and_original_restoration() {
    let f = Fixture::new(Game::Zzz);
    let initial = f.inventory();
    let original = files::hash(b"original");
    f.stage("1");
    let plan = f.install.plan(install()).unwrap();
    let local = plan.local.as_ref().unwrap();
    assert_eq!(local.before.layout, None);
    assert_eq!(local.before.files, BTreeMap::from([("dxcompiler.dll", original.clone())]));
    assert_eq!(local.after.original_compiler.as_ref(), Some(&original));
    assert_eq!(local.after.files.len(), 3);
    assert_eq!(local.after.files["dxcompiler.dll"], files::hash(COMPILER));
    assert_eq!(local.after.files[SCHEMA], files::hash(package(SCHEMA, "1").as_bytes()));
    assert_eq!(local.after.files["d3d12.dll"], files::hash(package(RUNTIME, "1").as_bytes()));
    let json = serde_json::to_value(&plan).unwrap();
    assert_eq!(json["local"]["after"]["layout"], "standalone");
    plan.apply(&f.install).unwrap();

    let same = f.install.plan(Intent::Ensure { release: "1".into() }).unwrap();
    assert!(same.ready() && !same.changed());
    let unchanged = same.local.unwrap();
    assert_eq!(unchanged.before.files, local.after.files);
    assert_eq!(unchanged.after.files, local.after.files);

    f.stage("2");
    let upgrade = f.install.plan(Intent::Ensure { release: "2".into() }).unwrap();
    let update = upgrade.local.as_ref().unwrap();
    assert_eq!(update.before.files, local.after.files);
    assert_eq!(update.before.release.as_deref(), Some("1"));
    assert_eq!(update.after.release.as_deref(), Some("2"));
    assert_eq!(update.after.layout, Some(Standalone));
    upgrade.apply(&f.install).unwrap();
    f.check("2");

    fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
    let repair = f.install.plan(Intent::Repair).unwrap();
    let repaired = repair.local.as_ref().unwrap();
    assert!(!repaired.before.files.contains_key("d3d12.dll"));
    assert_eq!(repaired.after.files, update.after.files);
    repair.apply(&f.install).unwrap();
    f.check("2");

    let remove = f.install.plan(Intent::Remove).unwrap();
    let last = remove.local.as_ref().unwrap();
    assert_eq!(last.before.layout, Some(Standalone));
    assert_eq!(last.before.files, repaired.after.files);
    assert_eq!(last.before.original_compiler, Some(original));
    assert_eq!(last.after.files, local.before.files);
    assert_eq!(last.after.original_compiler, None);
    assert_eq!((last.after.layout, last.after.release.as_ref()), (None, None));
    remove.apply(&f.install).unwrap();
    assert_eq!(initial, f.inventory());
    assert!(f.install.plan(Intent::Remove).unwrap().local.is_none());
}

#[test]
fn fresh_zzz_install_never_claims_an_unowned_runtime() {
    let f = Fixture::new(Game::Zzz);
    f.stage("1");
    let reviewed = f.install.plan(install()).unwrap();
    assert!(reviewed.ready());
    let receipt = f.install.record().unwrap().current;

    for (version, reason) in [("1", "external_activation"), ("2", "foreign_occupant")] {
        fs::write(f.bin.join("d3d12.dll"), package(RUNTIME, version)).unwrap();
        let before = f.inventory();
        assert!(matches!(reviewed.apply(&f.install), Err(Error::Stale)));
        let conflict = f.install.plan(install()).unwrap();
        assert!(!conflict.ready() && conflict.local.is_none());
        assert!(conflict.steps.iter().any(|s| s.name == "d3d12.dll" && s.reason == Some(reason)));
        assert!(matches!(conflict.apply(&f.install), Err(Error::Blocked)));
        assert_eq!(f.inventory(), before);
        assert_eq!(f.install.record().unwrap().current, receipt);
    }
}

#[test]
fn borrowed_files_survive_the_last_removal_without_ownership() {
    let f = Fixture::new(Game::Zzz);
    fs::write(f.bin.join("dxcompiler.dll"), COMPILER).unwrap();
    fs::write(f.bin.join(SCHEMA), package(SCHEMA, "1")).unwrap();
    let before = f.inventory();
    f.stage("1");
    let plan = f.install.plan(install()).unwrap();
    let local = plan.local.as_ref().unwrap();
    assert_eq!(local.after.borrowed, ["dxcompiler.dll", SCHEMA]);
    assert!(local.after.original_compiler.is_none());
    plan.apply(&f.install).unwrap();
    let remove = f.install.plan(Intent::Remove).unwrap();
    let last = remove.local.as_ref().unwrap();
    assert_eq!(last.before.borrowed, local.after.borrowed);
    assert!(last.after.borrowed.is_empty());
    assert_eq!(last.after.files, local.before.files);
    remove.apply(&f.install).unwrap();
    assert_eq!(f.inventory(), before);
}

#[test]
fn a_support_file_its_owner_took_away_is_created_again_and_goes_with_the_runtime() {
    for (game, name) in [Game::Zzz, Game::Wuwa].into_iter().flat_map(|game| ["dxcompiler.dll", SCHEMA].map(|name| (game, name))) {
        for again in [true, false] {
            let f = Fixture::new(game);
            fs::write(f.bin.join("dxcompiler.dll"), COMPILER).unwrap();
            fs::write(f.bin.join(SCHEMA), package(SCHEMA, "1")).unwrap();
            let mut initial = f.inventory();
            f.stage("1");
            f.commit(install());
            fs::remove_file(f.bin.join(name)).unwrap();
            if again {
                f.commit(Intent::Ensure { release: "1".into() });
                f.check("1");
            }
            f.commit(Intent::Remove);
            initial.remove(name);
            assert_eq!(f.inventory(), initial, "{name} {again}");
        }
    }
}

#[test]
fn a_game_update_over_our_compiler_is_the_original_from_then_on() {
    for (game, again) in [(Game::Zzz, true), (Game::Wuwa, true), (Game::Zzz, false), (Game::Wuwa, false)] {
        for borrowed in [true, false] {
            let f = Fixture::new(game);
            fs::write(f.bin.join("dxcompiler.dll"), if borrowed { COMPILER } else { b"original" }).unwrap();
            f.stage("1");
            f.commit(install());
            fs::write(f.bin.join("dxcompiler.dll"), b"newer").unwrap();
            if again {
                f.commit(Intent::Ensure { release: "1".into() });
                f.check("1");
            }
            f.commit(Intent::Remove);
            assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"newer");
        }
    }
}

#[test]
fn a_module_in_our_place_stops_a_deploy_and_outlives_a_removal() {
    for game in [Game::Zzz, Game::Wuwa] {
        let f = Fixture::new(game);
        let mut initial = f.inventory();
        f.fresh();
        initial.insert("d3d12.dll".into(), b"another tool".to_vec());
        fs::write(f.bin.join("d3d12.dll"), b"another tool").unwrap();
        f.blocked(Intent::Repair);
        f.blocked(Intent::Ensure { release: "1".into() });
        f.commit(Intent::Remove);
        assert_eq!(f.inventory(), initial);
    }
}

#[test]
fn missing_schema_follows_the_existing_game_policy() {
    let catalog = catalog(1).replace(SCHEMA, "unrelated.json");
    let f = Fixture::new(Game::Zzz);
    f.publish(&catalog);
    f.stage("1");
    let plan = f.install.plan(install()).unwrap();
    let after = &plan.local.as_ref().unwrap().after;
    assert!(!after.files.contains_key(SCHEMA));
    plan.apply(&f.install).unwrap();
    assert!(!f.bin.join(SCHEMA).exists());
    f.commit(Intent::Remove);
    drop(f);

    let strict = Fixture::new(Game::Wuwa);
    strict.publish(&catalog);
    let source = strict.install.store.source(strict.game);
    assert!(matches!(source.resolve("1", strict.temp.path()), Err(Error::Release(_))));
}

#[test]
fn zzz_binds_the_v2_inventory_and_preserves_its_scan_policy() {
    let f = Fixture::new(Game::Zzz);
    // Outside the fixed inventory. Only the strict policy checks this at final readback.
    fs::write(f.bin.join("winhttp.dll"), b"unrelated").unwrap();
    f.stage("1");
    let plan = f.install.plan(install()).unwrap();
    let old = f.install.record().unwrap().current;
    let release = f.install.store.source(f.game).release("1", false).unwrap();
    let mut seen = crate::plan::Observation::default();
    seen.files.insert(Slot::Compiler, files::hash(b"original"));
    seen.sizes.insert(Slot::Compiler, 8);
    let v2 = files::fingerprint(&(2, f.install.id(), &plan.intent, &old, &plan.next, Some(&release),
                                  &seen, &plan.steps)).unwrap();
    let prior = files::fingerprint(&(&v2, &plan.bindings)).unwrap();
    let record = f.install.record().unwrap();
    let bound = files::fingerprint(&(&prior, &record.target, &record.view, &record.others)).unwrap();
    assert_eq!(plan.revision, bound);
    assert!(matches!(f.install.apply(install(), &prior), Err(Error::Stale)));
    plan.apply(&f.install).unwrap();

    fs::write(f.bin.join("dxgi.dll"), b"foreign").unwrap();
    let blocked = f.install.plan(Intent::Repair).unwrap();
    assert!(!blocked.ready() && blocked.local.is_none());
    let remove = f.install.plan(Intent::Remove).unwrap();
    assert_eq!(remove.local.as_ref().unwrap().after.files["dxgi.dll"], files::hash(b"foreign"));
    remove.apply(&f.install).unwrap();
    assert_eq!(fs::read(f.bin.join("dxgi.dll")).unwrap(), b"foreign");
}

#[cfg(unix)]
#[test]
fn only_the_last_binding_gets_a_removal_inventory() {
    let f = Fixture::new(Game::Zzz);
    f.fresh();
    let mut target = f.install.record().unwrap().target;
    target.environment = prefix(f.temp.path(), "other");
    let other = f.install.attach(target).unwrap();
    let blocked = f.install.plan(Intent::Remove).unwrap();
    assert!(!blocked.ready() && blocked.local.is_none());
    other.unregister().unwrap();
    let last = f.install.plan(Intent::Remove).unwrap();
    assert!(last.ready() && last.local.is_some());
    last.apply(&f.install).unwrap();
}

#[test]
fn parked_tools_match_inspection_without_becoming_owned() {
    let f = installed();
    let name = "winmm.dll.disabled";
    let path = f.bin.join(name);
    fs::write(&path, "parked").unwrap();
    let inspection = f.install.inspect().unwrap();
    let observed: BTreeMap<_, _> = inspection.slots.iter()
        .filter_map(|s| s.sha256.clone().map(|hash| (s.name, hash))).collect();
    assert_eq!(observed[name], files::hash(b"parked"));
    assert!(inspection.slots.iter().any(|s| s.name == name && !s.owned && !s.drifted));
    for intent in [Intent::Repair, Intent::Remove] {
        let plan = f.install.plan(intent).unwrap();
        let local = plan.local.as_ref().unwrap();
        assert_eq!(local.before.files, observed);
        assert_eq!(local.after.files[name], observed[name]);
        assert!(!plan.steps.iter().any(|s| s.name == name));
    }
    let previous = f.install.plan(Intent::Remove).unwrap();
    fs::write(&path, "changed").unwrap();
    assert!(matches!(previous.apply(&f.install), Err(Error::Stale)));
    f.commit(Intent::Remove);
    assert_eq!(fs::read(&path).unwrap(), b"changed");
}

#[test]
fn joint_review_matches_independent_reads_and_requires_fresh_approval() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.stage("1");
        let check = |intent: Intent| {
            let review = f.install.review(intent.clone()).unwrap();
            let inspect = f.install.inspect().unwrap();
            assert_eq!(serde_json::to_value(&review.inspection).unwrap(), serde_json::to_value(inspect).unwrap());
            assert_eq!(review.plan.revision, f.install.plan(intent).unwrap().revision);
            if let Some(local) = &review.plan.local {
                assert_eq!(local.before.files, review.inspection.slots.iter()
                    .filter_map(|s| s.sha256.clone().map(|hash| (s.name, hash))).collect());
            }
            review.plan
        };
        let approved = check(install());
        let proxy = f.bin.join("d3d11.dll");
        fs::write(&proxy, "unmanaged").unwrap();
        assert!(!check(install()).ready());
        assert!(matches!(approved.apply(&f.install), Err(Error::Stale)));
        fs::remove_file(&proxy).unwrap();
        check(install()).apply(&f.install).unwrap();
        assert!(!check(Intent::Ensure { release: "1".into() }).changed());
        fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
        check(Intent::Repair).apply(&f.install).unwrap();
        fs::write(&proxy, "unmanaged").unwrap();
        assert!(check(Intent::Remove).ready());
        fs::remove_file(&proxy).unwrap();
        check(Intent::Remove).apply(&f.install).unwrap();
    }
}

#[test]
fn same_version_cannot_redefine_an_installed_runtime() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.fresh();
        let old = files::hash(package(RUNTIME, "1").as_bytes());
        f.publish(&catalog(2).replace(&old, &files::hash(b"different runtime")));
        let source = f.install.store.source(game);
        source.resolve("1", f.temp.path()).unwrap();
        let before = f.inventory();
        for intent in [Intent::Repair, Intent::Ensure { release: "1".into() }] {
            assert!(matches!(f.install.review(intent), Err(Error::Release("signed layout differs from receipt"))));
        }
        f.install.plan(Intent::Remove).unwrap();
        assert_eq!(f.inventory(), before);
    }
}
