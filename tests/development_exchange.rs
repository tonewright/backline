// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Standalone consumer of the inert producer exchange. No installation or checkout access.

use std::sync::{Arc, Mutex};

use backline_deploy::{Deployment, DevelopmentAuthority, DevelopmentBuild, DevelopmentEnrollment, DevelopmentRole,
                      DevelopmentTrust, Error, Game, Result};
use serde::Deserialize;

#[cfg(feature = "development-fixtures")]
use backline_deploy::DEVELOPMENT_VECTORS;
#[cfg(not(feature = "development-fixtures"))]
const DEVELOPMENT_VECTORS: &str = include_str!("fixtures/development-v1.json");

#[derive(Deserialize)]
struct Exchange {
    format: u32,
    vectors: [Vector; 2],
}

#[derive(Deserialize)]
struct Vector {
    game: Game,
    enrollment: Pins,
    inputs: Inputs,
    builds: [Build; 2],
    invalidated_checkout: String,
    modified_runtime: String,
}

#[derive(Deserialize)]
struct Pins {
    public_key: String,
    checkout: String,
    builder: String,
}

#[derive(Deserialize)]
struct Inputs {
    provenance: String,
    runtime: String,
    schema: String,
}

#[derive(Deserialize)]
struct Build {
    id: String,
    manifest: String,
    signature: String,
}

// Simulate the protected enrollment and current pointer separately from the producer bytes.
struct Registry {
    game: Game,
    pins: DevelopmentTrust,
    current: Mutex<Option<String>>,
}

impl DevelopmentAuthority for Registry {
    fn lookup(&self, checkout: &str, game: Game, profile: &str) -> Result<DevelopmentEnrollment> {
        if game != self.game || profile != "fast" || checkout != self.pins.checkout {
            return Err(Error::Blocked);
        }
        let current = self.current.lock().unwrap().clone().ok_or(Error::Blocked)?;
        Ok(DevelopmentEnrollment { trust: self.pins.clone(), current })
    }
}

#[test]
fn both_producer_vectors_require_live_authority_and_exact_roles() {
    let exchange: Exchange = serde_json::from_str(DEVELOPMENT_VECTORS).unwrap();
    assert_eq!(exchange.format, 1);
    assert_eq!(exchange.vectors.each_ref().map(|v| v.game), [Game::Wuwa, Game::Zzz]);
    for vector in exchange.vectors {
        let pins = DevelopmentTrust {
            public_key: hex::decode(vector.enrollment.public_key).unwrap().try_into().unwrap(),
            checkout: vector.enrollment.checkout,
            builder: vector.enrollment.builder,
        };
        let mut registry = Registry { game: vector.game, pins, current: Mutex::new(None) };
        let inputs = vector.inputs;
        let [first, second] = vector.builds.map(|record| {
            let bytes = record.manifest.as_bytes();
            let signature = hex::decode(record.signature).unwrap();
            let build = DevelopmentBuild::verify(&registry.pins, bytes, &signature).unwrap();
            assert_eq!(build.id().as_str(), record.id);
            assert_eq!(build.game(), vector.game);
            assert_eq!(build.profile(), "fast");
            assert_eq!(build.contracts()["settings"], 3);
            build.verify_provenance(inputs.provenance.as_bytes()).unwrap();
            build.verify_output(DevelopmentRole::Runtime, inputs.runtime.as_bytes()).unwrap();
            build.verify_output(DevelopmentRole::Schema, inputs.schema.as_bytes()).unwrap();
            assert!(build.verify_output(DevelopmentRole::Schema, inputs.runtime.as_bytes()).is_err());
            assert!(build.verify_output(DevelopmentRole::Runtime, vector.modified_runtime.as_bytes()).is_err());
            assert!(build.verify_provenance(b"changed").is_err());
            let mut changed = bytes.to_vec();
            changed.push(b'\n');
            assert!(DevelopmentBuild::verify(&registry.pins, &changed, &signature).is_err());
            assert!(build.recheck(&registry).is_err());
            build
        });
        assert_eq!(first.source_digest(), second.source_digest());
        assert_ne!(first.generation(), second.generation());
        assert_ne!(first.id(), second.id());
        *registry.current.lock().unwrap() = Some(first.id().as_str().into());
        first.recheck(&registry).unwrap();
        assert!(second.recheck(&registry).is_err());
        *registry.current.lock().unwrap() = Some(second.id().as_str().into());
        assert!(first.recheck(&registry).is_err());
        second.recheck(&registry).unwrap();
        let pins = registry.pins.clone();
        registry.pins.checkout = vector.invalidated_checkout;
        assert!(second.recheck(&registry).is_err());
        registry.pins = pins.clone();
        registry.pins.public_key[0] ^= 1;
        assert!(second.recheck(&registry).is_err());
        registry.pins = pins;
        let reader = Arc::new(registry);
        let authorized = second.authorize(reader.clone()).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let store = Deployment::open(scratch.path()).unwrap().with_development(&authorized);
        let source = store.source(vector.game);
        assert!(matches!(source.stage_development(&second, scratch.path()), Err(Error::Blocked)));
        assert!(matches!(source.stage_development(&authorized, scratch.path()), Err(Error::SharedStoreRequired)));
        *reader.current.lock().unwrap() = Some(first.id().as_str().into());
        assert!(matches!(source.stage_development(&authorized, scratch.path()), Err(Error::Stale)));
        *reader.current.lock().unwrap() = None;
        assert!(matches!(source.stage_development(&authorized, scratch.path()), Err(Error::Blocked)));
        assert!(authorized.recheck(reader.as_ref()).is_err());
        assert!(authorized.authorize(reader.clone()).is_err());
    }
}
