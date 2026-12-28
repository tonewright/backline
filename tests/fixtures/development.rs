// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Separate development producer and release signer. No executable payloads.

use super::*;
use crate::{DevelopmentAuthority, DevelopmentBuild, DevelopmentEnrollment, DevelopmentTrust, RuntimeOrigin};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use ring::signature::KeyPair;
use serde_json::{Value, json};

fn producer() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[46; 32]).unwrap()
}

fn trust(checkout: &str) -> DevelopmentTrust {
    DevelopmentTrust {
        public_key: producer().public_key().as_ref().try_into().unwrap(),
        builder: files::hash(b"builder"), checkout: files::hash(checkout.as_bytes()),
    }
}

fn evidence(game: Game, checkout: &str, generation: &str, runtime: &[u8]) -> Value {
    let output = |input: &[u8]| json!({"size": input.len(), "sha256": files::hash(input)});
    let trust = trust(checkout);
    json!({
        "format": 1, "game": game, "machine": "windows-x86_64", "checkout": trust.checkout,
        "builder": trust.builder, "source": files::hash(b"same source"), "profile": "fast",
        "generation": files::hash(generation.as_bytes()), "contracts": {"settings": 3},
        "runtime": output(runtime), "schema": output(b"schema"),
    })
}

// Match the producer's compact JSON field order, independently of serde_json's sorted Value map.
fn encoded(manifest: &Value) -> Vec<u8> {
    let mut fields = manifest.as_object().unwrap().clone();
    let mut pairs = Vec::new();
    for key in ["format", "game", "machine", "checkout", "builder", "source", "generation",
                "profile", "contracts", "runtime", "schema"] {
        let value = fields.remove(key).unwrap();
        let data = if matches!(key, "runtime" | "schema") && value.as_object().unwrap().len() == 2 {
            format!(r#"{{"size":{},"sha256":{}}}"#, value["size"], value["sha256"])
        } else {
            value.to_string()
        };
        pairs.push(format!(r#""{key}":{data}"#));
    }
    pairs.extend(fields.iter().map(|(key, value)| format!(r#""{key}":{value}"#)));
    format!("{{{}}}", pairs.join(",")).into_bytes()
}

struct Authority {
    game: Game,
    current: String,
    revoked: AtomicBool,
}

impl DevelopmentAuthority for Authority {
    fn lookup(&self, checkout: &str, game: Game, profile: &str) -> crate::Result<DevelopmentEnrollment> {
        if self.revoked.load(Ordering::SeqCst) || self.game != game || profile != "fast" {
            return Err(Error::Blocked);
        }
        let trust = ["A", "B"].map(trust).into_iter().find(|t| t.checkout == checkout).ok_or(Error::Blocked)?;
        Ok(DevelopmentEnrollment { trust, current: self.current.clone() })
    }
}

fn authority(build: &DevelopmentBuild) -> Arc<Authority> {
    Arc::new(Authority {
        game: build.game(), current: build.id().as_str().into(), revoked: AtomicBool::new(false),
    })
}

fn verify(pin: &DevelopmentTrust, manifest: &Value) -> crate::Result<DevelopmentBuild> {
    let bytes = encoded(manifest);
    let message = [&b"overtone.runtime.development.v1\0"[..], &bytes].concat();
    DevelopmentBuild::verify(pin, &bytes, producer().sign(&message).as_ref())
}

fn stage(f: &Fixture, checkout: &str, generation: &str, runtime: &[u8]) -> DevelopmentBuild {
    let build = verify(&trust(checkout), &evidence(f.game, checkout, generation, runtime)).unwrap();
    let dir = f.temp.path();
    fs::write(dir.join(SCHEMA), b"schema").unwrap();
    fs::write(dir.join(RUNTIME), runtime).unwrap();
    fs::write(dir.join("dxcompiler.dll"), COMPILER).unwrap();
    let source = f.install.store.source(f.game);
    let build = build.authorize(authority(&build)).unwrap();
    assert_eq!(source.stage_development(&build, dir).unwrap(), *build.id());
    build
}

fn select(build: &DevelopmentBuild) -> Intent {
    Intent::SelectDevelopment { build: build.id().clone() }
}

fn bind(f: &mut Fixture, build: &DevelopmentBuild) -> Arc<Authority> {
    let reader = authority(build);
    let authorized = build.authorize(reader.clone()).unwrap();
    f.install = f.install.store.with_development(&authorized).target(f.install.id()).unwrap();
    reader
}

#[test]
fn development_requires_separate_enrollment_exact_evidence_and_fixed_outputs() {
    let f = Fixture::new(Game::Wuwa);
    let pin = trust("A");
    let manifest = evidence(f.game, "A", "1", b"runtime");
    let bytes = encoded(&manifest);
    assert!(DevelopmentBuild::verify(&pin, &bytes, producer().sign(&bytes).as_ref()).is_err());
    let reordered = serde_json::to_vec(&manifest).unwrap();
    let message = [&b"overtone.runtime.development.v1\0"[..], &reordered].concat();
    assert!(DevelopmentBuild::verify(&pin, &reordered, producer().sign(&message).as_ref()).is_err());
    let ordered = String::from_utf8(bytes.clone()).unwrap().replace("\"settings\":3", "\"settings\":3,\"profile\":2");
    let message = [&b"overtone.runtime.development.v1\0"[..], ordered.as_bytes()].concat();
    let build = DevelopmentBuild::verify(&pin, ordered.as_bytes(), producer().sign(&message).as_ref()).unwrap();
    assert_eq!(build.contracts()["profile"], 2);
    assert!(verify(&trust("B"), &manifest).is_err());
    let wrong = DevelopmentTrust { public_key: signer().public_key().as_ref().try_into().unwrap(), ..trust("A") };
    assert!(verify(&wrong, &manifest).is_err());
    for (field, invalid) in [
        ("extra", json!("path")), ("builder", json!(files::hash(b"other"))),
        ("contracts", json!({"settings": 4})), ("contracts", json!({})), ("game", json!("example")),
        ("machine", json!("linux")), ("generation", json!("version")), ("profile", json!("other")),
        ("profile", json!("dev")), ("contracts", json!({"settings": 3, "bad key": 1})),
        ("schema", json!({"size":1,"sha256":files::hash(b"s"),"name":"d3d12.dll"})),
        ("runtime", json!({"size":0,"sha256":files::hash(b"")})),
    ] {
        let mut bad = manifest.clone();
        bad[field] = invalid;
        assert!(verify(&pin, &bad).is_err(), "{field}");
    }
    let duplicate = String::from_utf8(bytes).unwrap().replace("\"settings\":3", "\"settings\":4,\"settings\":3");
    let message = [&b"overtone.runtime.development.v1\0"[..], duplicate.as_bytes()].concat();
    assert!(DevelopmentBuild::verify(&pin, duplicate.as_bytes(), producer().sign(&message).as_ref()).is_err());
    let build = verify(&pin, &manifest).unwrap();
    let dir = f.temp.path();
    let store = &f.install.store;
    let source = store.source(f.game);
    assert!(matches!(source.stage_development(&build, dir), Err(Error::Blocked)));
    let build = build.authorize(authority(&build)).unwrap();
    fs::write(dir.join("dxcompiler.dll"), b"foreign").unwrap();
    fs::write(dir.join(RUNTIME), b"runtime").unwrap();
    fs::write(dir.join(SCHEMA), b"schema").unwrap();
    assert!(source.stage_development(&build, dir).is_err());
    fs::write(dir.join("dxcompiler.dll"), COMPILER).unwrap();
    assert!(store.source(Game::Zzz).stage_development(&build, dir).is_err());
    source.stage_development(&build, dir).unwrap();
    fs::write(dir.join(RUNTIME), b"Runtime").unwrap();
    assert!(source.stage_development(&build, dir).is_err());
    assert!(store.accepted_catalog().unwrap().is_none());
    assert!(f.install.plan(select(&build)).is_err());
    assert!(f.status().origin().is_none());
}

#[test]
fn exact_origin_survives_switches_repair_and_return_on_both_games() {
    for game in [Game::Wuwa, Game::Zzz] {
        let mut f = Fixture::new(game);
        let empty = f.inventory();
        f.fresh();
        let plain = f.install.clone();
        let floor = plain.store.accepted_catalog().unwrap().unwrap();
        let a = stage(&f, "A", "1", b"dev");
        let b = stage(&f, "B", "1", b"dev");
        let c = stage(&f, "B", "2", b"dev");
        assert_ne!(a.id(), b.id());
        assert_ne!(b.id(), c.id());
        bind(&mut f, &a);
        let review = f.install.review(select(&a)).unwrap();
        let preview = review.plan.local.as_ref().unwrap();
        assert_eq!(preview.before.origin(), Some(RuntimeOrigin::Signed("1".into())));
        assert_eq!(preview.after.origin(), Some(RuntimeOrigin::Development(a.id().clone())));
        assert!(review.plan.apply(&plain).is_err());
        review.plan.apply(&f.install).unwrap();
        assert_eq!(f.status().origin(), preview.after.origin());
        assert_eq!(f.status().release, None);
        assert!(plain.plan(Intent::Repair).is_err());
        assert!(f.install.plan(Intent::Ensure { release: "1".into() }).is_err());
        assert!(f.install.plan(select(&b)).is_err());
        let inventory = f.inventory();
        for build in [&b, &c] {
            bind(&mut f, build);
            let plan = f.install.plan(select(build)).unwrap();
            assert!(plan.ready() && plan.changed());
            drop(plan.apply(&f.install).unwrap());
            let reopened = Deployment::isolated(f.temp.path()).unwrap().target(plain.id()).unwrap();
            let guard = reopened.read_guard().unwrap();
            let actual = reopened.status(&Snapshot::from_names(["idle"])).unwrap();
            assert_eq!(actual.generation, plan.generation + 1);
            assert_eq!(actual.last_revision, Some(plan.revision.clone()));
            assert_eq!(actual.development.as_ref(), Some(build.id()));
            assert_eq!(guard.origin(), actual.origin());
            assert_eq!(guard.origin(), plan.local.as_ref().unwrap().after.origin());
            guard.check().unwrap();
            drop(guard);
            assert!(!f.install.plan(select(build)).unwrap().changed());
            assert_eq!(f.inventory(), inventory);
            assert!(plan.apply(&f.install).is_err());
        }
        let dll = f.bin.join("d3d12.dll");
        fs::write(&dll, b"foreign").unwrap();
        f.blocked(Intent::Repair);
        f.blocked(Intent::Remove);
        fs::remove_file(&dll).unwrap();
        f.commit(Intent::Repair);
        assert_eq!(f.inventory(), inventory);
        let now = plain.store.accepted_catalog().unwrap().unwrap();
        assert_eq!((now.sequence(), now.digest()), (floor.sequence(), floor.digest()));
        f.install = plain;
        f.stage("2");
        f.commit(Intent::ReturnToSigned { release: "2".into() });
        f.check("2");
        assert_eq!(f.status().development, None);
        f.commit(Intent::Remove);
        assert_eq!(f.inventory(), empty);
    }
}

#[test]
fn development_respects_borrowed_absence_and_removes_without_producer_or_catalog() {
    for game in [Game::Wuwa, Game::Zzz] {
        let mut f = Fixture::new(game);
        let empty = f.inventory();
        let build = stage(&f, "A", "1", b"dev");
        let plain = f.install.clone();
        bind(&mut f, &build);
        let path = f.bin.join(SCHEMA);
        fs::write(&path, "schema").unwrap();
        f.commit(select(&build));
        fs::remove_file(&path).unwrap();
        f.blocked(Intent::Repair);
        f.blocked(select(&build));
        f.install = plain;
        let removal = f.install.plan(Intent::Remove).unwrap();
        fs::write(&path, "schema").unwrap();
        assert!(removal.apply(&f.install).is_err());
        fs::remove_file(&path).unwrap();
        f.commit(Intent::Remove);
        assert_eq!(f.inventory(), empty);
        assert!(f.status().origin().is_none());
    }
}

#[test]
fn development_and_signed_return_recheck_catalog_and_recover_exact_prior_state() {
    for game in [Game::Wuwa, Game::Zzz] {
        let mut f = Fixture::new(game);
        f.fresh();
        f.stage("2");
        let a = stage(&f, "A", "1", b"A");
        let b = stage(&f, "B", "1", b"B");
        bind(&mut f, &a);
        let prior = f.install.plan(select(&a)).unwrap();
        let floor = f.install.store.accepted_catalog().unwrap().unwrap();
        f.publish(&catalog(2));
        f.stage("1");
        assert!(prior.apply(&f.install).is_err());
        let source = f.install.store.source(f.game).at_catalog(&floor);
        assert!(matches!(source.stage_development(&a, f.temp.path()), Err(crate::Error::Stale)));
        interruption::interrupt(&f, select(&a));
        bind(&mut f, &b);
        interruption::interrupt(&f, select(&b));
        let back = Intent::ReturnToSigned { release: "2".into() };
        let approved = f.install.plan(back.clone()).unwrap();
        f.publish(&catalog(3).replace("version = \"2\"", "version = \"2\"\nwithdrawn = true"));
        let source = f.install.store.source(f.game);
        assert!(source.resolve("2", f.temp.path()).is_err());
        assert!(approved.apply(&f.install).is_err());
        f.publish(&catalog(2));
        assert!(source.resolve("2", f.temp.path()).is_err());
        assert_eq!(f.status().development.as_ref(), Some(b.id()));
        f.publish(&catalog(4));
        f.stage("2");
        interruption::interrupt(&f, back);
        f.check("2");
        f.commit(Intent::Remove);
        assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
    }
}

#[test]
fn plain_store_recovers_an_interrupted_switch_then_returns_or_removes_without_a_producer() {
    for game in [Game::Wuwa, Game::Zzz] {
        for exit in [Intent::Remove, Intent::ReturnToSigned { release: "2".into() }] {
            let mut f = Fixture::new(game);
            let empty = f.inventory();
            let id = f.install.id().to_owned();
            let (before, prior, next, revision, reader) = {
                let a = stage(&f, "A", "1", b"A");
                bind(&mut f, &a);
                f.commit(select(&a));
                let before = f.inventory();
                let b = stage(&f, "B", "1", b"B");
                let reader = Arc::downgrade(&bind(&mut f, &b));
                let plan = f.install.review(select(&b)).unwrap().plan;
                interruption::interrupt_first_write(&f, &plan);
                (before, a.id().clone(), b.id().clone(), plan.revision, reader)
            };
            drop(f.install);
            assert!(reader.upgrade().is_none());
            for input in [RUNTIME, SCHEMA, "dxcompiler.dll"] {
                fs::remove_file(f.temp.path().join(input)).unwrap();
            }
            f.install = Deployment::isolated(f.temp.path()).unwrap().target(&id).unwrap();
            let status = f.status();
            assert!(status.recovery_required);
            assert_eq!(status.origin(), Some(RuntimeOrigin::Development(prior.clone())));
            assert!(f.install.inspect().unwrap().slots.iter().any(|slot| slot.drifted));
            assert!(matches!(f.install.read_guard(), Err(Error::RecoveryRequired)));
            let pending = f.install.pending_deployment().unwrap().unwrap();
            assert_eq!(pending.target.as_ref(), Some(&id));
            assert_eq!(pending.revision.as_ref(), Some(&revision));
            let origins = pending.origins.unwrap();
            assert_eq!(origins.before, status.origin());
            assert_eq!(origins.after, Some(RuntimeOrigin::Development(next)));
            assert!(matches!(f.install.review(exit.clone()), Err(Error::RecoveryRequired)));
            assert!(matches!(f.install.recover_revision("wrong"), Err(Error::Stale)));
            f.install.recover_revision(&revision).unwrap();
            assert!(f.install.pending_deployment().unwrap().is_none());
            assert_eq!(before, f.inventory());
            let guard = f.install.read_guard().unwrap();
            assert_eq!(guard.origin(), status.origin());
            assert_eq!(f.status().generation, status.generation);
            assert!(f.install.inspect().unwrap().slots.iter().all(|slot| !slot.drifted));
            guard.check().unwrap();
            drop(guard);
            assert!(f.install.review(Intent::Repair).is_err());
            assert!(f.install.prepare_development(&prior).is_err());
            let expected = match &exit {
                Intent::ReturnToSigned { release } => {
                    f.stage(release);
                    Some(RuntimeOrigin::Signed(release.clone()))
                }
                _ => None,
            };
            let review = f.install.review(exit.clone()).unwrap();
            let local = review.plan.local.as_ref().unwrap();
            assert_eq!(local.before.origin(), status.origin());
            assert_eq!(local.after.origin(), expected);
            interruption::interrupt(&f, exit);
            assert_eq!(f.status().origin(), expected);
            if expected.is_some() {
                f.check("2");
                f.commit(Intent::Remove);
            }
            assert_eq!(f.inventory(), empty);
            assert!(f.status().origin().is_none());
        }
    }
}

#[test]
fn development_play_binds_exact_build_route_and_live_files() {
    #[cfg(windows)]
    if spawned() {
        return;
    }
    for game in [Game::Wuwa, Game::Zzz] {
        let mut f = Fixture::new(game);
        let plain = f.install.clone();
        let paths = plain.settings(Edit::Paths).unwrap();
        plain.configure(paths.edit, &paths.revision).unwrap();
        let a = stage(&f, "A", "1", b"dev");
        let b = stage(&f, "B", "1", b"dev");
        let enrollment = bind(&mut f, &a);
        let plan = f.install.plan(select(&a)).unwrap();
        let revoked = a.authorize(enrollment.clone()).unwrap();
        enrollment.revoked.store(true, Ordering::SeqCst);
        assert!(f.install.store.source(game).stage_development(&revoked, f.temp.path()).is_err());
        assert!(f.install.review(select(&a)).is_err());
        assert!(plan.apply(&f.install).is_err());
        assert!(f.status().origin().is_none());
        let enrollment = bind(&mut f, &a);
        let before = f.inventory();
        let result = f.install.apply_with_progress(select(&a), &plan.revision, |progress| {
            if progress.completed == 1 {
                enrollment.revoked.store(true, Ordering::SeqCst);
            }
            true
        });
        assert!(matches!(result, Err(Error::Blocked)));
        assert_eq!(f.inventory(), before);
        assert!(plain.pending_deployment().unwrap().is_none());
        assert!(f.status().origin().is_none());
        let enrollment = bind(&mut f, &a);
        f.commit(select(&a));
        let install = &f.install;
        let base = f.temp.path();
        let files = game.description().unwrap().at(base.join("game")).unwrap();
        #[cfg(windows)]
        let launch = Launch::windows(files);
        #[cfg(target_os = "linux")]
        let launch = {
            use crate::prelude::{Prefix, Umu};
            fs::write(base.join("proton"), "fixture").unwrap();
            Launch::umu(files, Prefix::open(base.join("pfx")).unwrap(), Umu::new("/bin/true", base))
        };
        let valid = match game {
            Game::Wuwa => launch.clone().arg("-dx12").arg("-krqlv=sd"),
            _ => launch.clone().arg("-force-d3d12"),
        };
        assert!(install.prepare_current(a.id().as_str()).is_err());
        assert!(install.prepare_development(b.id()).is_err());
        assert!(plain.prepare_development(a.id()).is_err());
        let hold = install.prepare_development(a.id()).unwrap();
        enrollment.revoked.store(true, Ordering::SeqCst);
        assert!(install.begin_launch(&hold.token, valid.clone()).is_err());
        plain.cancel(&hold.token).unwrap();
        assert!(install.prepare_development(a.id()).is_err());
        assert!(install.review(Intent::Repair).is_err());
        assert!(plain.review(Intent::Remove).unwrap().plan.ready());
        let enrollment = bind(&mut f, &a);
        let install = &f.install;
        let hold = install.prepare_development(a.id()).unwrap();
        let other = plain.store.with_development(&b).target(plain.id()).unwrap();
        assert!(other.begin_launch(&hold.token, valid.clone()).is_err());
        assert!(install.begin_dispatch(&hold.token).is_err());
        assert!(install.begin_launch(&hold.token, launch).is_err());
        assert!(plain.begin_launch(&hold.token, valid.clone()).is_err());
        assert!(install.plan(Intent::Remove).is_err());
        assert!(install.store.source(game).stage_development(&a, f.temp.path()).is_err());
        let dll = f.bin.join("d3d12.dll");
        fs::write(&dll, b"changed").unwrap();
        assert!(install.begin_launch(&hold.token, valid.clone()).is_err());
        fs::write(&dll, b"dev").unwrap();
        drop(install.begin_launch(&hold.token, valid.clone()).unwrap());
        assert!(install.begin_launch(&hold.token, valid).is_err());
        plain.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
        let implicit = ["-krqlv=sd".to_owned()];
        assert!(install.review_external_play(&implicit).is_err());
        if cfg!(windows) && game == Game::Wuwa {
            let approved = install.review_development_play(&implicit).unwrap();
            assert_eq!(approved.build, *a.id());
            let hold = install.prepare_development_play(&approved).unwrap();
            enrollment.revoked.store(true, Ordering::SeqCst);
            assert!(install.begin_external_play(&hold.token, &implicit).is_err());
            plain.cancel(&hold.token).unwrap();
            assert!(install.prepare_development_play(&approved).is_err());
            bind(&mut f, &a);
            let install = &f.install;
            let approved = install.review_development_play(&implicit).unwrap();
            let hold = install.prepare_development_play(&approved).unwrap();
            assert!(install.begin_dispatch(&hold.token).is_err());
            assert!(install.begin_external_play(&hold.token, &["-dx12".into(), implicit[0].clone()]).is_err());
            assert!(plain.begin_external_play(&hold.token, &implicit).is_err());
            assert!(other.begin_external_play(&hold.token, &implicit).is_err());
            install.begin_external_play(&hold.token, &implicit).unwrap();
            assert!(install.begin_external_play(&hold.token, &implicit).is_err());
            plain.reconcile_cancelled(&f.status().hold_revision.unwrap()).unwrap();
            bind(&mut f, &b);
            f.commit(select(&b));
            assert!(f.install.prepare_development_play(&approved).is_err());
        } else {
            assert!(install.review_development_play(&implicit).is_err());
        }
    }
}

#[test]
fn development_refuses_alternate_placement_damaged_objects_and_mixed_records() {
    let mut f = Fixture::new(Game::Wuwa);
    let build = stage(&f, "A", "1", b"dev");
    bind(&mut f, &build);
    let plan = f.install.plan(select(&build)).unwrap();
    fs::write(f.cached(b"dev"), b"bad").unwrap();
    assert!(plan.apply(&f.install).is_err());
    assert_eq!(f.status().generation, 0);
    stage(&f, "A", "1", b"dev");
    fs::write(f.bin.join("d3d12.dll"), b"dev").unwrap();
    f.blocked(select(&build));
    fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
    f.commit(select(&build));
    let good = f.install.record().unwrap();
    let mut mixed = f.install.record().unwrap();
    mixed.current.version = Some("1".into());
    f.install.save(&mixed).unwrap();
    assert!(matches!(f.install.plan(Intent::Remove), Err(crate::Error::Record)));
    mixed.current.version = None;
    mixed.format = 2;
    f.install.save(&mixed).unwrap();
    assert!(f.install.inspect().is_err());
    f.install.save(&good).unwrap();
    fs::remove_file(f.cached(b"original")).unwrap();
    f.blocked(Intent::Repair);
    f.blocked(Intent::Remove);
    fs::write(f.cached(b"original"), b"original").unwrap();
    f.commit(Intent::Remove);
    f.install.unregister().unwrap();
    let managed = f.install.store.register(Target { placement: Placement::ManagedExternal, ..good.target }).unwrap();
    assert!(managed.plan(select(&build)).is_err());
    assert!(managed.plan(Intent::ReturnToSigned { release: "1".into() }).is_err());
}
