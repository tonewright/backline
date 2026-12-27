// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local producer trust is provided by the embedding host, never by a release or a directory.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use ring::signature;
use serde::{Deserialize, Serialize};

use crate::{Artifact, Deployment, Error, Game, Placement, Result, Source, catalog::Slot, files, release};

const DOMAIN: &[u8] = b"overtone.runtime.development.v1\0";

/// A content and provenance commitment. Knowing an ID grants no authority.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DevelopmentId(String);

impl DevelopmentId {
    /// Lowercase SHA-256 identity for host comparisons.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn valid(&self) -> bool {
        files::valid(&self.0, 64)
    }
}

/// Committed game-local runtime selection. An empty registration has no origin.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeOrigin {
    /// Runtime version from the accepted catalog.
    Signed(String),
    /// Authenticated local build, independent of signed version history.
    Development(DevelopmentId),
}

impl RuntimeOrigin {
    pub(crate) fn from_parts(version: &Option<String>, build: &Option<DevelopmentId>) -> Option<Self> {
        build.clone().map(Self::Development).or_else(|| version.clone().map(Self::Signed))
    }
}

/// Trusted host inputs from independent enrollment. Never take these from a package or request.
pub struct DevelopmentTrust {
    /// Raw Ed25519 public key of the enrolled runtime producer.
    pub public_key: [u8; 32],
    /// SHA-256 identity of this checkout instance, renewed when a worktree is reused.
    pub checkout: String,
    /// SHA-256 of the approved builder.
    pub builder: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Output {
    size: u64,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    format: u32,
    game: Game,
    machine: String,
    checkout: String,
    builder: String,
    source: String,
    generation: String,
    profile: String,
    #[serde(deserialize_with = "contracts")]
    contracts: BTreeMap<String, u32>,
    runtime: Output,
    schema: Output,
}

// A repeated contract must never overwrite an incompatible value in another consumer.
fn contracts<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<BTreeMap<String, u32>, D::Error> {
    struct Contracts;

    impl<'de> serde::de::Visitor<'de> for Contracts {
        type Value = BTreeMap<String, u32>;

        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("a contract map")
        }

        fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> std::result::Result<Self::Value, M::Error> {
            let mut pins = BTreeMap::new();
            while let Some((name, version)) = map.next_entry()? {
                if pins.insert(name, version).is_some() {
                    return Err(serde::de::Error::custom("duplicate contract"));
                }
            }
            Ok(pins)
        }
    }

    input.deserialize_map(Contracts)
}

/// Verified evidence for a single authorized operation. Reverify host trust before each use.
#[derive(Clone, Debug, Serialize)]
pub struct DevelopmentBuild {
    pub(crate) id: DevelopmentId,
    game: Game,
    artifacts: Vec<Artifact>,
    contracts: BTreeMap<String, u32>,
    source: String,
    generation: String,
    profile: String,
}

impl DevelopmentBuild {
    /// Verify the detached raw signature and fixed output roles. The host approves the exact ID separately.
    pub fn verify(trust: &DevelopmentTrust, manifest: &[u8], signature: &[u8]) -> Result<Self> {
        if manifest.len() > 16 * 1024 || signature.len() != 64 || release::release_key(&trust.public_key) {
            return Err(Error::Release("invalid development evidence"));
        }
        let message = [DOMAIN, manifest].concat();
        signature::UnparsedPublicKey::new(&signature::ED25519, trust.public_key)
            .verify(&message, signature).map_err(|_| Error::Release("untrusted development evidence"))?;
        let shape: serde_json::Value = serde_json::from_slice(manifest)
            .map_err(|_| Error::Release("invalid development evidence"))?;
        if !shape["runtime"].is_object() || !shape["schema"].is_object() {
            return Err(Error::Release("expected development output objects"));
        }
        let e: Evidence = serde_json::from_slice(manifest).map_err(|_| Error::Release("invalid development evidence"))?;
        if e.format != 1 || !e.game.supports_standalone(Placement::GameLocal)
            || e.machine != "windows-x86_64" || e.checkout != trust.checkout || e.builder != trust.builder
            || [&e.checkout, &e.builder, &e.source, &e.generation].iter().any(|v| !files::valid(v, 64))
            || !matches!(e.profile.as_str(), "dev" | "fast" | "measure" | "release")
            || !e.contracts.contains_key("settings") || !release::compatible(&e.contracts) {
            return Err(Error::Release("incompatible development evidence"));
        }
        let artifacts = release::artifacts(e.game, &[
            release::Asset::local(release::RUNTIME, e.runtime.size, e.runtime.sha256),
            release::Asset::local(Slot::Schema.name(), e.schema.size, e.schema.sha256),
        ])?;
        let id = DevelopmentId(files::hash(&[&trust.public_key[..], &message].concat()));
        Ok(Self {
            id, game: e.game, artifacts, contracts: e.contracts,
            source: e.source, generation: e.generation, profile: e.profile,
        })
    }

    /// Exact producer and manifest identity, including checkout and generation.
    pub fn id(&self) -> &DevelopmentId {
        &self.id
    }

    /// The one game named by this evidence.
    pub fn game(&self) -> Game {
        self.game
    }

    /// Producer's exact reviewed source snapshot digest, including local edits.
    pub fn source_digest(&self) -> &str {
        &self.source
    }

    /// Unique producer build generation, independent of receipt generation.
    pub fn generation(&self) -> &str {
        &self.generation
    }

    /// Producer build profile. Even a release profile remains a local build.
    pub fn profile(&self) -> &str {
        &self.profile
    }

    /// Authenticated product contract requirements.
    pub fn contracts(&self) -> &BTreeMap<String, u32> {
        &self.contracts
    }

    /// Complete import requirements, including the independent compiler pin.
    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }
}

impl Deployment {
    /// Scope a clone of this store to one verified build. No trust is persisted.
    /// Hold the host's authority lock and discard this handle and its targets when the lock ends.
    pub fn with_development(&self, build: &DevelopmentBuild) -> Self {
        let mut scoped = self.clone();
        scoped.development = Some(Arc::new(build.clone()));
        scoped
    }

    pub(crate) fn build_for(&self, game: Game, id: &DevelopmentId) -> Result<&DevelopmentBuild> {
        self.development.as_deref().filter(|b| b.game == game && b.id == *id).ok_or(Error::Blocked)
    }
}

impl Source<'_> {
    /// Import authenticated producer outputs into the shared cache. Never changes the signed floor.
    /// Both build outputs must be present even on cache hits. The compiler may already be cached.
    pub fn stage_development(&self, build: &DevelopmentBuild, directory: &Path) -> Result<DevelopmentId> {
        self.store.check_store(self.game)?;
        if self.game != build.game {
            return Err(Error::Blocked);
        }
        let _lock = self.store.lock()?;
        self.store.idle(self.game)?;
        self.development_floor()?;
        let input = files::directory(&files::absolute(directory)?)?;
        let cache = files::directory(&self.store.objects())?;
        for entry in &build.artifacts {
            if entry.cached_size(&cache)?.is_some() {
                if entry.slot != Slot::Compiler {
                    let (hash, size) = files::content(&input, &entry.name)?.ok_or(Error::Release("missing build output"))?;
                    if hash != entry.sha256 {
                        return Err(Error::Release("development output changed"));
                    }
                    entry.check_size(size)?;
                }
            } else {
                let file = files::required(&input, &entry.name)?;
                files::cache(&self.store.objects(), file, &entry.sha256, entry.size)?;
            }
        }
        Ok(build.id.clone())
    }
}
