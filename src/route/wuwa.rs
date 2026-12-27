// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::Dir;

use super::{ExternalOptions, GraphicsSelection, Policy};
use crate::{Environment, Error, Result, files, store::Record};

const SD: &str = "-krqlv=sd";
const HD: &str = "-krqlv=hd";
const UHD: &str = "-krqlv=uhd";
pub(super) const TIERS: &[&str] = &[SD, HD, UHD];

// Keep rejecting a misplaced or malformed tier switch even on routes without tiers.
pub(super) fn is_tier_option(arg: &str) -> bool {
    arg.split('=').next().is_some_and(|key| key.eq_ignore_ascii_case("-krqlv"))
}

pub(super) fn external(record: &Record, options: &[String]) -> Result<ExternalOptions> {
    if record.target.environment != Environment::Windows {
        return Err(Error::Blocked);
    }
    let selected = record.target.game.requirements().select(options, Policy::WuwaTrial)?;
    let tier = selected.tier.ok_or(Error::Blocked)?;
    let content = content(record, tier, Policy::WuwaTrial)?;
    let graphics = match selected.graphics {
        Some(_) => GraphicsSelection::ExplicitDx12,
        None => GraphicsSelection::ImplicitUnconfirmed,
    };
    let options = selected.graphics.into_iter().chain([tier]).map(String::from).collect();
    Ok(ExternalOptions { graphics, options, content })
}

pub(super) fn content(record: &Record, tier_option: &str, policy: Policy) -> Result<Option<String>> {
    let folder = match tier_option {
        SD => return Ok(None),
        HD => "HD",
        UHD => "UHD",
        _ => return Err(Error::Setup("unknown texture tier")),
    };
    let root = files::directory(&files::absolute(&record.target.root)?)?;
    tier(&root, folder, policy)
}

type Version = [u32; 3];

fn version(value: &str) -> Option<Version> {
    let mut words = value.split('.');
    let mut read = || words.next()?.parse().ok();
    let tuple = [read()?, read()?, read()?];
    words.next().is_none().then_some(tuple)
}

// Flattening also requires JSON objects. Positional arrays cannot identify a tier.
#[derive(serde::Deserialize)]
struct Listing {
    #[serde(flatten)]
    _extra: serde::de::IgnoredAny,
    bundles: Bundles,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "UPPERCASE")]
struct Bundles {
    #[serde(flatten)]
    _extra: serde::de::IgnoredAny,
    #[serde(default)]
    hd: Bundle,
    #[serde(default)]
    uhd: Bundle,
}

#[derive(Default, serde::Deserialize)]
struct Bundle {
    #[serde(flatten)]
    _extra: serde::de::IgnoredAny,
    #[serde(deserialize_with = "bundle_version")]
    version: Option<Version>,
}

fn bundle_version<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<Option<Version>, D::Error> {
    let text: String = serde::Deserialize::deserialize(input)?;
    let parsed = version(&text).filter(|_| text.bytes().all(|c| c.is_ascii_digit() || c == b'.'));
    parsed.map(Some).ok_or_else(|| serde::de::Error::custom("invalid bundle version"))
}

fn tier(root: &Dir, folder: &str, policy: Policy) -> Result<Option<String>> {
    let dir = root.open_dir_nofollow("Client")?.open_dir_nofollow("Content")
        .and_then(|dir| dir.open_dir_nofollow(folder))
        .map_err(|_| Error::Setup("selected texture tier is unavailable"))?;
    let name = "launcherDownloadConfig.json";
    let invalid = || Error::Setup("cannot verify the launcher's texture versions");
    let Some(file) = files::open(root, name)? else {
        return if policy == Policy::Strict { Ok(None) } else { Err(invalid()) };
    };
    let bytes = files::read_bounded(file, 1024 * 1024)?;
    let (hd, uhd) = match policy {
        Policy::Strict => {
            let listing: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            let read = |key: &str| version(listing["bundles"][key]["version"].as_str()?);
            (read("HD"), read("UHD"))
        }
        Policy::WuwaTrial => {
            let listing: Listing = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            (listing.bundles.hd.version, listing.bundles.uhd.version)
        }
    };
    let (a, b) = if folder == "HD" { (hd, uhd) } else { (uhd, hd) };
    if policy == Policy::WuwaTrial && a.is_none() {
        return Err(invalid());
    }
    if let (Some(a), Some(b)) = (a, b) && a < b {
        return Err(Error::Setup("update this texture tier in the game's launcher"));
    }
    if policy == Policy::Strict {
        return Ok(None);
    }
    let meta = dir.dir_metadata()?;
    files::fingerprint(&(meta.dev(), meta.ino(), files::hash(&bytes))).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_needs_a_folder_and_must_not_be_behind() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("Client/Content/HD")).unwrap();
        let root = files::directory(temp.path()).unwrap();
        tier(&root, "HD", Policy::Strict).unwrap();
        assert!(tier(&root, "UHD", Policy::Strict).is_err());
        std::fs::write(temp.path().join("launcherDownloadConfig.json"),
            r#"{"bundles":{"HD":{"version":"1.9.9"},"UHD":{"version":"1.10.0"}}}"#).unwrap();
        assert!(tier(&root, "HD", Policy::Strict).is_err());
    }
}
