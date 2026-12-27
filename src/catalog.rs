// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Trusted descriptions shared by discovery, deployment and launch coordination.

mod slots;
mod target;

pub use slots::RuntimeLayout;
pub(crate) use slots::{ADDONS, RUNTIME_V1, Slot};
pub(crate) use target::Opened;
pub use target::{Environment, Placement, Target, View};

use std::ffi::OsStr;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::Result;

/// Validated installation layouts. The example uses inert text files.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    /// Wuthering Waves with a separate wrapper and client.
    Wuwa,
    /// Zenless Zone Zero with a single D3D12 runtime.
    Zzz,
    /// Disposable layout used by the quickstart and conformance tests.
    Example,
}

// Only compiled descriptions can grant a destination or a deployment capability.
// The original layout order is part of the v1 receipt contract.
pub(crate) struct Description {
    images: [&'static str; 2],
    directory: &'static str,
    pub hold: &'static str,
    pub section: Option<&'static str>,
    pub console: Option<[&'static str; 3]>,
    custody: bool,
    pub addons: &'static [Slot],
    local: LocalRuntime,
    observer: OnceLock<prelude_launch::Game>,
    graphics: &'static [&'static str],
    incompatible: &'static [&'static str],
    pub textures: Option<TexturePolicy>,
    external: Option<ExternalPolicy>,
    discovery: Option<DiscoveryHints>,
}

/// Optional installation sources for a host's discovery pass. Hints grant no authority.
/// Validate each candidate with Prelude and keep distinct manifest routes separate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DiscoveryHints {
    /// Accept Kuro installation records from the Windows reader.
    pub kuro: bool,
    /// Product identifier for the HoYoPlay reader, when applicable.
    pub hoyoplay_id: Option<&'static str>,
    /// Enable Steam discovery with this additional folder hint under steamapps/common.
    /// A folder match alone supplies neither an app ID nor a launch route.
    pub steam_folder: Option<&'static str>,
    keyword: &'static str,
}

impl DiscoveryHints {
    /// Match an immediate entry name using the game's ASCII keyword, ignoring ASCII case.
    pub fn matches_folder_name(&self, name: impl AsRef<OsStr>) -> bool {
        let word = self.keyword.as_bytes();
        name.as_ref().as_encoded_bytes().windows(word.len()).any(|part| part.eq_ignore_ascii_case(word))
    }
}

// These select reviewed validators, never caller-provided paths or flags.
#[derive(Clone, Copy)]
pub(crate) enum TexturePolicy {
    Wuwa,
}

pub(crate) mod wuwa {
    pub const SD: &str = "-krqlv=sd";
    pub const HD: &str = "-krqlv=hd";
    pub const UHD: &str = "-krqlv=uhd";
}

impl TexturePolicy {
    fn options(self) -> &'static [&'static str] {
        match self {
            Self::Wuwa => &[wuwa::SD, wuwa::HD, wuwa::UHD],
        }
    }

    // Reject malformed or misplaced tier switches even on games without tiers.
    pub fn reserved(arg: &str) -> bool {
        fn key(option: &str) -> &str {
            option.split_once('=').map_or(option, |(key, _)| key)
        }
        let name = key(arg);
        Game::ALL.iter().filter_map(|game| game.spec().textures)
            .any(|policy| policy.options().iter().any(|option| name.eq_ignore_ascii_case(key(option))))
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ExternalPolicy {
    WindowsWuwa,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LocalRuntime {
    ReversibleProxy,
    StandaloneOnly,
    Example,
}

impl Game {
    /// Built-in descriptions in CLI order, including the inert example.
    pub const ALL: &'static [Self] = &[Self::Wuwa, Self::Zzz, Self::Example];

    pub(crate) fn spec(self) -> &'static Description {
        static WUWA: Description = Description {
            images: ["Wuthering Waves.exe", "Client-Win64-Shipping.exe"],
            directory: "Client/Binaries/Win64",
            hold: "wuwa-start.json",
            section: Some("Game.wuwa"),
            console: Some(["Client", "Config", "UserEngine.ini"]),
            custody: true,
            addons: ADDONS,
            local: LocalRuntime::ReversibleProxy,
            observer: OnceLock::new(),
            graphics: &["-dx12", "-d3d12"],
            incompatible: &["-dx11", "-d3d11"],
            textures: Some(TexturePolicy::Wuwa),
            external: Some(ExternalPolicy::WindowsWuwa),
            discovery: Some(DiscoveryHints {
                kuro: true, hoyoplay_id: None, steam_folder: Some("Wuthering Waves"), keyword: "wuthering",
            }),
        };
        static ZZZ: Description = Description {
            images: ["ZenlessZoneZero.exe"; 2],
            directory: "",
            hold: "zzz-start.json",
            section: Some("Game.zzz"),
            console: None,
            custody: false,
            addons: &[],
            local: LocalRuntime::StandaloneOnly,
            observer: OnceLock::new(),
            graphics: &["-force-d3d12"],
            incompatible: &["-force-d3d11"],
            textures: None,
            external: None,
            discovery: Some(DiscoveryHints {
                kuro: false, hoyoplay_id: Some("nap_global"), steam_folder: None, keyword: "zenless",
            }),
        };
        static EXAMPLE: Description = Description {
            images: ["Backline-Example.exe"; 2],
            directory: "",
            hold: "example-start.json",
            section: None,
            console: None,
            custody: false,
            addons: &[],
            local: LocalRuntime::Example,
            observer: OnceLock::new(),
            graphics: &[],
            incompatible: &[],
            textures: None,
            external: None,
            discovery: None,
        };
        match self {
            Self::Wuwa => &WUWA,
            Self::Zzz => &ZZZ,
            Self::Example => &EXAMPLE,
        }
    }

    /// Optional sources beyond explicit paths and generic launcher records.
    /// The inert example has no discovery hints.
    pub fn discovery_hints(self) -> Option<&'static DiscoveryHints> {
        self.spec().discovery.as_ref()
    }

    /// Arguments the launch owner must reconcile with the chosen route before preparing.
    pub fn requirements(self) -> Requirements {
        let spec = self.spec();
        Requirements {
            graphics: spec.graphics,
            incompatible: spec.incompatible,
            tiers: spec.textures.map_or(&[], TexturePolicy::options),
        }
    }

    /// Whether registration and plan review take Overtone custody before Backline locks.
    /// Release read guards before review and recheck the registration after reacquiring them.
    /// Retirement additionally requires game-local placement.
    pub fn uses_overtone_custody(self) -> bool {
        self.spec().custody
    }

    /// Supported local layouts in legacy-default-first order. Empty for other placements.
    pub fn runtime_layouts(self, placement: Placement) -> &'static [RuntimeLayout] {
        use RuntimeLayout::*;
        if placement != Placement::GameLocal {
            return &[];
        }
        match self.spec().local {
            LocalRuntime::ReversibleProxy => &[Proxy, Standalone],
            LocalRuntime::StandaloneOnly => &[Standalone],
            LocalRuntime::Example => &[],
        }
    }

    // Shared by v1 receipts and acquisitions that omit a layout.
    pub(crate) fn legacy_layout(self) -> Option<RuntimeLayout> {
        self.runtime_layouts(Placement::GameLocal).first().copied()
    }

    pub(crate) fn reversible(self) -> bool {
        self.spec().local == LocalRuntime::ReversibleProxy
    }

    pub(crate) fn strict_layout(self, layout: Option<RuntimeLayout>) -> bool {
        layout.is_some() && self.reversible()
    }

    pub(crate) fn forbids_dxgi(self) -> bool {
        self.spec().local == LocalRuntime::StandaloneOnly
    }

    pub(crate) fn is_example(self) -> bool {
        self.spec().local == LocalRuntime::Example
    }

    // Scan the full runtime inventory, including conflicting names we cannot write.
    pub(crate) fn slots(self) -> &'static [Slot] {
        match self.spec().local {
            LocalRuntime::ReversibleProxy | LocalRuntime::StandaloneOnly => RUNTIME_V1,
            LocalRuntime::Example => &[Slot::Example],
        }
    }

    pub(crate) fn runtime_slot(self, slot: Slot) -> bool {
        if self.is_example() {
            return slot == Slot::Example;
        }
        self.slots().contains(&slot) && self.runtime_layouts(Placement::GameLocal).iter()
            .any(|layout| layout.includes(slot))
    }

    pub(crate) fn writable(self, slot: Slot) -> bool {
        self.runtime_slot(slot) || self.spec().addons.contains(&slot)
    }

    pub(crate) fn images(self) -> [&'static str; 2] {
        self.spec().images
    }

    pub(crate) fn directory(self) -> &'static str {
        self.spec().directory
    }

    pub(crate) fn observer(self) -> Result<&'static prelude_launch::Game> {
        let entry = &self.spec().observer;
        if let Some(game) = entry.get() {
            return Ok(game);
        }
        let game = self.description()?;
        Ok(entry.get_or_init(|| game))
    }

    /// Build a Prelude description without touching the installation.
    pub fn description(self) -> Result<prelude_launch::Game> {
        let [starter, client] = self.images();
        let path = if self.directory().is_empty() {
            client.to_owned()
        } else {
            format!("{}/{client}", self.directory())
        };
        Ok(prelude_launch::Game::new(starter, &path)?)
    }
}

/// Caller obligations. Backline cannot inspect options held by another launcher.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Requirements {
    /// Accepted graphics options in preference order. Supply one when nonempty.
    pub graphics: &'static [&'static str],
    /// Graphics options that prevent activation.
    pub incompatible: &'static [&'static str],
    /// Select exactly one installed and current texture tier when nonempty.
    pub tiers: &'static [&'static str],
}
