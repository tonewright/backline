// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use cap_std::fs::Dir;
use ring::signature;
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime, macros::format_description};

use crate::{Error, Game, Result, files};

const KEYS: [&str; 2] = [
    "a86b5d6075466797f555a237d88d82d699301519b27f589ec3636e32728a7774",
    "2f59419be6d6b483bd9c3bd2cb458d6a73048dad4fee39894b5772825a2e24f1",
];

const COMPILER: &str = "9a5100511e127c6a2fc78edf984f95074a76d35b90c90c4d342430a5ae160e9b";
const DXC: &str = "https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.9.2607/dxc_2026_07_29.zip#bin/x64/dxcompiler.dll";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Slot {
    Compiler,
    Schema,
    D3d12,
    Dxgi,
    Startup,
    Example,
    ReshadeDxgi,
    ReshadeD3d12,
    Winmm,
    DisabledDxgi,
    DisabledD3d12,
    DisabledWinmm,
}

impl Slot {
    pub fn all(game: Game) -> &'static [Self] {
        use Slot::*;
        match game {
            Game::Example => &[Example],
            _ => &[Compiler, Schema, D3d12, Dxgi, Startup],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Compiler => "dxcompiler.dll",
            Self::Schema => "overtone.settings.json",
            Self::D3d12 => "d3d12.dll",
            Self::Dxgi => "dxgi.dll",
            Self::Startup => "version.dll",
            Self::Example => "backline-example.txt",
            Self::ReshadeDxgi => "dxgi.reshade.dll",
            Self::ReshadeD3d12 => "d3d12.reshade.dll",
            Self::Winmm => "winmm.dll",
            Self::DisabledDxgi => "dxgi.reshade.dll.disabled",
            Self::DisabledD3d12 => "d3d12.reshade.dll.disabled",
            Self::DisabledWinmm => "winmm.dll.disabled",
        }
    }
}

/// A verified acquisition requirement. The compiler digest covers the extracted file.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Artifact {
    /// Basename expected in the import directory.
    pub name: String,
    /// Name required by the runtime.
    pub destination: String,
    /// Caller-owned download location.
    pub url: String,
    /// SHA-256 of the required bytes.
    pub sha256: String,
    /// Signed length, when present.
    pub size: Option<u64>,
    #[serde(skip)]
    pub(crate) slot: Slot,
}

impl Artifact {
    pub(crate) fn check_size(&self, size: u64) -> Result<()> {
        if self.size.is_some_and(|expected| size != expected) {
            return Err(Error::Release("wrong artifact length"));
        }
        Ok(())
    }
}

/// A selected compatible runtime. Obtained through [crate::Deployment::resolve].
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Release {
    pub(crate) sequence: u64,
    pub(crate) version: String,
    pub(crate) artifacts: Vec<Artifact>,
}

impl Release {
    /// Exact release chosen by the caller.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The files required for this layout.
    pub fn artifacts(&self) -> &[Artifact] {
        &self.artifacts
    }

    pub(crate) fn artifact(&self, slot: Slot) -> Option<&Artifact> {
        self.artifacts.iter().find(|item| item.slot == slot)
    }

    pub(crate) fn example(version: &str) -> Result<Self> {
        if !matches!(version, "demo-1" | "demo-2") {
            return Err(Error::Release("unknown example"));
        }
        let name = Slot::Example.name().to_owned();
        Ok(Self {
            version: version.into(),
            sequence: 0,
            artifacts: vec![Artifact {
                name: name.clone(),
                destination: name,
                url: String::new(),
                sha256: files::hash(version.as_bytes()),
                size: Some(version.len() as u64),
                slot: Slot::Example,
            }],
        })
    }
}

#[derive(Deserialize)]
pub(crate) struct Index {
    format: u32,
    sequence: u64,
    expires: String,
    release: Vec<Row>,
}

#[derive(Deserialize)]
struct Row {
    product: String,
    version: String,
    #[serde(default)]
    withdrawn: bool,
    contracts: BTreeMap<String, u32>,
    #[serde(default)]
    file: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    url: String,
    size: u64,
    sha256: String,
    machine: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Accepted {
    pub sequence: u64,
    pub digest: String,
    pub signature: String,
}

impl Accepted {
    pub fn verify(&self, bytes: &[u8], game: Game, version: &str, installed: bool) -> Result<Release> {
        let keys = KEYS.map(|k| hex::decode(k).expect("embedded key"));
        let index = parse(bytes, &self.signature, &keys, installed)?;
        let selected = select(&index, game, version)?;
        if self.digest != files::hash(bytes) || self.sequence != selected.sequence {
            return Err(Error::Record);
        }
        Ok(selected)
    }
}

pub(crate) fn accept(dir: &Dir, floor: Option<&Accepted>) -> Result<(Accepted, Vec<u8>, Index)> {
    let bytes = files::read(dir, "index.toml", files::INDEX_LIMIT)?;
    let signature = String::from_utf8(files::read(dir, "index.toml.sig", 512)?).map_err(|_| Error::Record)?;
    let keys = KEYS.map(|k| hex::decode(k).expect("embedded key"));
    let index = parse(&bytes, &signature, &keys, false)?;
    let digest = files::hash(&bytes);
    if floor.is_some_and(|f| f.sequence > index.sequence || (f.sequence == index.sequence && f.digest != digest)) {
        return Err(Error::Release("older or inconsistent release index"));
    }
    Ok((Accepted { sequence: index.sequence, digest, signature }, bytes, index))
}

fn parse(bytes: &[u8], signature: &str, keys: &[Vec<u8>], installed: bool) -> Result<Index> {
    let sig = hex::decode(signature.trim()).map_err(|_| Error::Release("invalid signature encoding"))?;
    if !keys.iter().any(|key| signature::UnparsedPublicKey::new(&signature::ED25519, key).verify(bytes, &sig).is_ok()) {
        return Err(Error::Release("untrusted release index"));
    }
    let index: Index = toml::from_slice(bytes).map_err(|_| Error::Release("invalid release index"))?;
    let date = Date::parse(&index.expires, format_description!("[year]-[month]-[day]"))
        .map_err(|_| Error::Release("invalid expiry"))?;
    if index.format != 1 || (!installed && date < OffsetDateTime::now_utc().date()) {
        return Err(Error::Release("unsupported or expired release index"));
    }
    Ok(index)
}

pub(crate) fn select(index: &Index, game: Game, version: &str) -> Result<Release> {
    let mut rows = index.release.iter().filter(|r| r.product == "runtime" && r.version == version);
    let row = rows.next().ok_or(Error::Release("no such runtime"))?;
    let contracts: BTreeMap<String, u32> = toml::from_str(include_str!("contracts.toml")).expect("contract pins");
    if rows.next().is_some() || row.withdrawn || contracts.iter().any(|(k, v)| row.contracts.get(k).is_some_and(|n| n != v)) {
        return Err(Error::Release("ambiguous, withdrawn or incompatible runtime"));
    }

    let mut artifacts = Vec::new();
    for &slot in Slot::all(game) {
        let name = match slot {
            Slot::Compiler => {
                artifacts.push(Artifact {
                    name: slot.name().into(), destination: slot.name().into(), url: DXC.into(),
                    sha256: COMPILER.into(), size: None, slot,
                });
                continue;
            }
            Slot::Schema => slot.name(),
            Slot::D3d12 if game == Game::Zzz => "overtone-d3d12-runtime.dll",
            Slot::D3d12 => "overtone-d3d12.dll",
            Slot::Dxgi if game == Game::Wuwa => "overtone-dxgi.dll",
            Slot::Startup if game == Game::Wuwa => "overtone-start.dll",
            _ => continue,
        };
        let mut files = row.file.iter().filter(|a| a.name == name);
        let Some(asset) = files.next() else {
            if matches!(slot, Slot::Schema | Slot::Startup) {
                continue;
            }
            return Err(Error::Release("runtime lacks a required module"));
        };
        if files.next().is_some() || !files::valid(&asset.sha256, 64) || asset.size == 0 || asset.size > files::ARTIFACT_LIMIT
            || asset.machine.as_deref().is_some_and(|m| m != "windows-x86_64") {
            return Err(Error::Release("invalid or incompatible artifact"));
        }
        artifacts.push(Artifact {
            name: name.into(),
            destination: slot.name().into(),
            url: asset.url.clone(),
            sha256: asset.sha256.clone(),
            size: Some(asset.size),
            slot,
        });
    }
    Ok(Release { sequence: index.sequence, version: version.into(), artifacts })
}

#[cfg(test)]
mod tests;
