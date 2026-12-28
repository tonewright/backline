// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Launcher-declared requirements and fixed, observable activation slots.

use std::collections::{BTreeMap, BTreeSet};

use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};

use crate::catalog::Slot;
use crate::{Error, Game, Result};

/// Effective launch inputs. Supply enabled tools only, including any planned settings writers.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchProfile {
    /// Final game arguments, already tokenized. Never persisted in a hold.
    pub arguments: Vec<String>,
    /// Independent tool requirements. Empty means the launcher asserts there are none.
    pub tools: Vec<GraphicsTool>,
}

/// One independent participant. A tool with no graphics API constraint may omit `api`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphicsTool {
    /// Unique launcher-local identifier.
    pub id: String,
    /// Required graphics API.
    pub api: Option<GraphicsApi>,
    /// Resources requiring exclusive ownership.
    pub claims: Vec<Resource>,
}

/// An API required by an enabled graphics tool.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsApi {
    /// Direct3D 11.
    D3d11,
    /// Direct3D 12.
    D3d12,
}

/// Exclusive activation slots or configuration writers.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Resource {
    /// DXGI proxy.
    Dxgi,
    /// Direct3D 11 proxy.
    D3d11,
    /// Direct3D 12 proxy.
    D3d12,
    /// Version proxy.
    Version,
    /// Multimedia proxy.
    Winmm,
    /// Debug helper proxy.
    Dbghelp,
    /// HTTP proxy DLL.
    Winhttp,
    /// Internet services proxy DLL.
    Wininet,
    /// Writer of the game's UserEngine.ini.
    UserEngineIni,
}

/// A specific disagreement to show before staging or asking for approval.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Conflict {
    /// Two participants require different rendering backends.
    GraphicsApi {
        /// Participants in declaration order. The reserved name `runtime` denotes this deployment.
        owners: [String; 2],
        /// Required APIs in the same order.
        required: [GraphicsApi; 2],
    },
    /// Independent participants require exclusive access to one resource.
    Exclusive {
        /// Contested resource.
        resource: Resource,
        /// All participants requiring it.
        owners: Vec<String>,
    },
}

impl LaunchProfile {
    /// Diagnose external activation conflicts without opening a store or touching a game.
    /// Check actual arguments and installed content separately with [crate::Installation::preflight].
    pub fn conflicts(&self, game: Game) -> Result<Vec<Conflict>> {
        let mut ids = BTreeSet::from(["runtime"]);
        let mut claims: BTreeMap<Resource, Vec<String>> = BTreeMap::new();
        let mut api = None;
        let mut conflicts = Vec::new();
        if !game.is_example() {
            api = Some(("runtime", GraphicsApi::D3d12));
            // The external route requires a clean proxy path, even for names absent from the release.
            for slot in PROXIES {
                claims.insert(slot, vec!["runtime".into()]);
            }
        }
        for tool in &self.tools {
            if !valid_id(&tool.id) || !ids.insert(&tool.id) {
                return Err(Error::Setup("invalid or duplicate graphics tool identifier"));
            }
            if let Some(required) = tool.api {
                let (owner, selected) = *api.get_or_insert((&tool.id, required));
                if selected != required {
                    conflicts.push(Conflict::GraphicsApi {
                        owners: [owner.into(), tool.id.clone()], required: [selected, required],
                    });
                }
            }
            for &resource in &tool.claims {
                let owners = claims.entry(resource).or_default();
                if owners.last() == Some(&tool.id) {
                    return Err(Error::Setup("duplicate graphics claim"));
                }
                owners.push(tool.id.clone());
            }
        }
        for (resource, owners) in claims {
            if owners.len() > 1 {
                conflicts.push(Conflict::Exclusive { resource, owners });
            }
        }
        Ok(conflicts)
    }
}

const PROXIES: [Resource; 8] = [
    Resource::Dxgi, Resource::D3d11, Resource::D3d12, Resource::Version, Resource::Winmm,
    Resource::Dbghelp, Resource::Winhttp, Resource::Wininet,
];

impl Resource {
    fn proxy(self) -> Option<&'static str> {
        Some(match self {
            Self::Dxgi => Slot::Dxgi.name(),
            Self::D3d11 => "d3d11.dll",
            Self::D3d12 => Slot::D3d12.name(),
            Self::Version => Slot::Startup.name(),
            Self::Winmm => Slot::Winmm.name(),
            Self::Dbghelp => "dbghelp.dll",
            Self::Winhttp => "winhttp.dll",
            Self::Wininet => "wininet.dll",
            Self::UserEngineIni => return None,
        })
    }
}

// Inspect names, never read an unrelated game compiler or infer tool identity from its filename.
pub(crate) fn occupants(dir: &Dir) -> Result<Vec<&'static str>> {
    let mut found = BTreeSet::new();
    for entry in dir.entries()? {
        let name = entry?.file_name();
        let Some(raw) = name.to_str() else { continue };
        if let Some(slot) = occupant(dir, raw)? {
            found.insert(slot);
        }
    }
    Ok(found.into_iter().collect())
}

const MAX_TOOL_ID_LEN: usize = 128;

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= MAX_TOOL_ID_LEN
        && id.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

pub(crate) fn occupant(dir: &Dir, raw: &str) -> Result<Option<&'static str>> {
    let normalized = raw.trim_end_matches([' ', '.']);
    let mut reserved = PROXIES.into_iter().filter_map(Resource::proxy).chain(crate::chain::NAMES);
    let slot = reserved.find(|slot| normalized.eq_ignore_ascii_case(slot));
    if raw == crate::chain::ROOT && crate::chain::inactive(dir)? {
        return Ok(None);
    }
    Ok(slot)
}
