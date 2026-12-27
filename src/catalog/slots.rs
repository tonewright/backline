// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed destination names and receipt keys. A release supplies artifact bytes only.

use serde::{Deserialize, Serialize};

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
    pub fn is_module(self) -> bool {
        matches!(self, Self::Dxgi | Self::D3d12 | Self::Startup)
    }

    pub const fn name(self) -> &'static str {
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

// This is also the inventory allowed by handoff v1. Keep the names and dependency order
// stable even if a future runtime needs additional slots. Removal uses the reverse order.
pub(crate) const RUNTIME_V1: &[Slot] = &[
    Slot::Compiler, Slot::Schema, Slot::D3d12, Slot::Dxgi, Slot::Startup,
];

pub(crate) const ADDONS: &[Slot] = &[
    Slot::ReshadeDxgi, Slot::ReshadeD3d12, Slot::Winmm,
    Slot::DisabledDxgi, Slot::DisabledD3d12, Slot::DisabledWinmm,
];

/// Runtime files installed beside the client. A layout never selects a different game.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeLayout {
    /// DXGI proxy, D3D12 stub and startup module.
    Proxy,
    /// Single D3D12 runtime with no DXGI or startup module.
    Standalone,
}

impl RuntimeLayout {
    pub(crate) fn includes(self, slot: Slot) -> bool {
        match slot {
            Slot::Compiler | Slot::Schema | Slot::D3d12 => true,
            Slot::Dxgi | Slot::Startup => self == Self::Proxy,
            _ => false,
        }
    }
}
