// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Detect active third-party chains without adopting or moving their files.

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;

use crate::{Result, catalog::Slot};

pub(crate) const ROOT: &str = "overtone-chain";
pub(crate) const NAMES: [&str; 3] = [ROOT, Slot::ReshadeDxgi.name(), Slot::ReshadeD3d12.name()];

pub(crate) fn inactive(dir: &Dir) -> Result<bool> {
    let chain = dir.open_dir_nofollow(ROOT)?;
    for entry in chain.entries()? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() || !matches!(entry.file_name().to_str(), Some("off" | "kept")) {
            return Ok(false);
        }
    }
    Ok(true)
}
