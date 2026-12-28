// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Local producer trust is provided by the embedding host, never by a release or a directory.

use std::{collections::BTreeMap, path::Path, sync::Arc};

use ring::signature;
use serde::{Deserialize, Serialize};

use crate::{Artifact, Deployment, Error, Game, Placement, Result, Source, catalog::Slot, files, release};

const DEVELOPMENT_MANIFEST_LIMIT: usize = 16 * 1024;
const GENERATION_BYTES: usize = 32;
const ED25519_SIGNATURE_BYTES: usize = 64;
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
        files::valid_digest(&self.0)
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

/// Role from the signed development manifest. The compiler always has an independent pin.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevelopmentRole {
    /// Full D3D12 runtime.
    Runtime,
    /// Runtime settings schema.
    Schema,
}

/// Current selection returned from protected producer state under the host's reference lock.
pub struct DevelopmentEnrollment {
    /// Independent pins, including the still-enrolled checkout.
    pub trust: DevelopmentTrust,
    /// Exact lowercase ID read from the protected current selection.
    pub current: String,
}

/// Host reader for the authoritative enrollment and current selection.
/// Refuse missing, retired, ambiguous or inaccessible state. Never consult a package for pins.
pub trait DevelopmentAuthority: Send + Sync + std::panic::RefUnwindSafe {
    /// Read afresh under the host inventory lock. Do not call Backline or wait for a lock here.
    fn lookup(&self, checkout: &str, game: Game, profile: &str) -> Result<DevelopmentEnrollment>;
}

/// Trusted host inputs from independent enrollment. Never take these from a package or request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DevelopmentTrust {
    /// Raw Ed25519 public key of the enrolled runtime producer.
    pub public_key: [u8; 32],
    /// SHA-256 identity of this checkout instance, renewed when a worktree is reused.
    pub checkout: String,
    /// SHA-256 of the approved builder.
    pub builder: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Output {
    size: u64,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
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
    #[serde(deserialize_with = "contracts", serialize_with = "write_contracts")]
    contracts: Vec<(String, u32)>,
    runtime: Output,
    schema: Output,
}

// The producer writes contracts in their original order. Preserve that order for the encoding check.
fn write_contracts<S: serde::Serializer>(values: &[(String, u32)], out: S) -> std::result::Result<S::Ok, S::Error> {
    out.collect_map(values.iter().map(|(k, v)| (k, v)))
}

// A repeated contract must never overwrite an incompatible value in another consumer.
fn contracts<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<Vec<(String, u32)>, D::Error> {
    struct Contracts;

    impl<'de> serde::de::Visitor<'de> for Contracts {
        type Value = Vec<(String, u32)>;

        fn expecting(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str("a contract map")
        }

        fn visit_map<M: serde::de::MapAccess<'de>>(self, mut map: M) -> std::result::Result<Self::Value, M::Error> {
            let mut pins = Vec::new();
            let mut names = std::collections::BTreeSet::new();
            while let Some((name, version)) = map.next_entry::<String, u32>()? {
                if !name.starts_with(|c: char| c.is_ascii_lowercase())
                    || !name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-'))
                    || !names.insert(name.clone()) {
                    return Err(serde::de::Error::custom("invalid or duplicate contract"));
                }
                pins.push((name, version));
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
    #[serde(skip)]
    trust: DevelopmentTrust,
    #[serde(skip)]
    authority: Option<Reader>,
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
        if manifest.len() > DEVELOPMENT_MANIFEST_LIMIT || signature.len() != ED25519_SIGNATURE_BYTES
            || release::release_key(&trust.public_key) {
            return Err(Error::Release("invalid development evidence"));
        }
        let message = [DOMAIN, manifest].concat();
        signature::UnparsedPublicKey::new(&signature::ED25519, trust.public_key)
            .verify(&message, signature).map_err(|_| Error::Release("untrusted development evidence"))?;
        let e: Evidence = serde_json::from_slice(manifest).map_err(|_| Error::Release("invalid development evidence"))?;
        if serde_json::to_vec(&e).map_err(|_| Error::Record)? != manifest {
            return Err(Error::Release("unexpected development encoding"));
        }
        let contracts = e.contracts.into_iter().collect::<BTreeMap<_, _>>();
        if e.format != 1 || !e.game.supports_standalone(Placement::GameLocal)
            || e.machine != "windows-x86_64" || e.checkout != trust.checkout || e.builder != trust.builder
            || [&e.checkout, &e.builder, &e.source].iter().any(|v| !files::valid_digest(v))
            || !files::valid_hex(&e.generation, GENERATION_BYTES * 2)
            || !matches!(e.profile.as_str(), "fast" | "measure" | "release")
            || !contracts.contains_key("settings") || !release::compatible(&contracts) {
            return Err(Error::Release("incompatible development evidence"));
        }
        let artifacts = release::artifacts(e.game, &[
            release::Asset::local(release::RUNTIME, e.runtime.size, e.runtime.sha256),
            release::Asset::local(Slot::Schema.name(), e.schema.size, e.schema.sha256),
        ])?;
        let id = DevelopmentId(files::hash(&[&trust.public_key[..], &message].concat()));
        Ok(Self {
            id, game: e.game, artifacts, contracts, trust: trust.clone(), authority: None,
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

    /// Compare fresh independent pins and the exact current generation with this verified build.
    pub fn recheck(&self, authority: &dyn DevelopmentAuthority) -> Result<()> {
        let fresh = authority.lookup(&self.trust.checkout, self.game, self.profile())?;
        if fresh.trust != self.trust || fresh.current != self.id.as_str() {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// Attach the live host reader for this operation. Discard the result when leaving the host lock.
    /// Only a trusted native host may supply this reader. Renew it after consent or restart.
    pub fn authorize(&self, authority: Arc<dyn DevelopmentAuthority>) -> Result<Self> {
        self.recheck(authority.as_ref())?;
        let mut verified = self.clone();
        verified.authority = Some(Reader(authority));
        Ok(verified)
    }

    fn require_authority(&self) -> Result<()> {
        let reader = self.authority.as_ref().ok_or(Error::Blocked)?;
        self.recheck(reader.0.as_ref())
    }

    /// Check the exact producer provenance document. The host reviews its build inputs separately.
    pub fn verify_provenance(&self, bytes: &[u8]) -> Result<()> {
        if files::hash(bytes) != self.source {
            return Err(Error::Release("development provenance changed"));
        }
        Ok(())
    }

    /// Check a producer output by role, independently of any filesystem or installation.
    pub fn verify_output(&self, role: DevelopmentRole, bytes: &[u8]) -> Result<()> {
        let slot = match role {
            DevelopmentRole::Runtime => Slot::D3d12,
            DevelopmentRole::Schema => Slot::Schema,
        };
        let artifact = self.artifacts.iter().find(|a| a.slot == slot).ok_or(Error::Record)?;
        artifact.check_size(bytes.len() as u64)?;
        if files::hash(bytes) != artifact.sha256 {
            return Err(Error::Release("development output changed"));
        }
        Ok(())
    }

    pub(crate) fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }
}

#[derive(Clone)]
struct Reader(Arc<dyn DevelopmentAuthority>);

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DevelopmentAuthority")
    }
}

impl Deployment {
    /// Scope a clone of this store to one verified build. No trust is persisted.
    /// Hold the host's authority lock and discard this handle and its targets when the lock ends.
    /// Selection, repair and Play require a live reader attached by [DevelopmentBuild::authorize].
    pub fn with_development(&self, build: &DevelopmentBuild) -> Self {
        let mut scoped = self.clone();
        scoped.development = Some(Arc::new(build.clone()));
        scoped
    }

    pub(crate) fn build_for(&self, game: Game, id: &DevelopmentId) -> Result<&DevelopmentBuild> {
        let build = self.development.as_deref().filter(|b| b.game == game && b.id == *id).ok_or(Error::Blocked)?;
        build.require_authority()?;
        Ok(build)
    }
}

impl Source<'_> {
    /// Import authenticated producer outputs into the shared cache. Never changes the signed floor.
    /// Both build outputs must be present even on cache hits. The compiler may already be cached.
    pub fn stage_development(&self, build: &DevelopmentBuild, directory: &Path) -> Result<DevelopmentId> {
        build.require_authority()?;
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
        build.require_authority()?;
        Ok(build.id.clone())
    }
}
