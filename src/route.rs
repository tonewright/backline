// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::Dir;

use crate::{Error, Game, Installation, Requirements, Result, files};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Route {
    Strict,
    Kuro,
}

impl Requirements {
    /// Validate already tokenized, effective game arguments. No shell parsing or argument rewriting.
    pub fn validate(&self, arguments: &[String]) -> Result<()> {
        self.validate_route(arguments, Route::Strict)
    }

    pub(crate) fn validate_route(&self, arguments: &[String], route: Route) -> Result<()> {
        let mut graphics = 0;
        let mut tiers = 0;
        for arg in arguments {
            let has = |options: &[&str]| options.iter().any(|option| option.eq_ignore_ascii_case(arg));
            if has(self.incompatible) {
                return Err(Error::Setup("incompatible graphics option"));
            }
            if has(self.graphics) {
                graphics += 1;
            } else if has(self.tiers) {
                tiers += 1;
            } else if arg.split('=').next().is_some_and(|s| s.eq_ignore_ascii_case("-krqlv")) {
                return Err(Error::Setup("unknown texture tier"));
            } else if route == Route::Kuro {
                return Err(Error::Setup("unknown Kuro graphics or texture option"));
            }
        }
        let expected = usize::from(!self.graphics.is_empty());
        if graphics > expected || (route == Route::Strict && graphics != expected)
            || tiers != usize::from(!self.tiers.is_empty()) {
            return Err(Error::Setup("check the graphics and texture tier options"));
        }
        Ok(())
    }
}

impl Installation {
    /// Check the caller's effective arguments, installed tier and runtime paths while idle.
    /// This does not reserve a start or prove that a launcher honors these arguments.
    pub fn preflight(&self, arguments: &[String]) -> Result<()> {
        let (_locks, record) = self.access(crate::access::Mode::Review)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        self.opened(&record, false)?;
        crate::profile::check(&record)?;
        check_arguments(&record, arguments)
    }
}

pub(crate) fn check_arguments(record: &crate::store::Record, arguments: &[String]) -> Result<()> {
    record.target.game.requirements().validate(arguments)?;
    content(record, arguments, Route::Strict).map(|_| ())
}

pub(crate) fn content(
    record: &crate::store::Record, arguments: &[String], route: Route,
) -> Result<Option<String>> {
    if record.target.game == Game::Wuwa {
        for folder in ["HD", "UHD"] {
            let flag = format!("-krqlv={folder}");
            if arguments.iter().any(|arg| arg.eq_ignore_ascii_case(&flag)) {
                let root = files::directory(&files::absolute(&record.target.root)?)?;
                return tier(&root, folder, route);
            }
        }
    }
    Ok(None)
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

fn tier(root: &Dir, folder: &str, route: Route) -> Result<Option<String>> {
    let dir = root.open_dir_nofollow("Client")?.open_dir_nofollow("Content")
        .and_then(|dir| dir.open_dir_nofollow(folder))
        .map_err(|_| Error::Setup("selected texture tier is unavailable"))?;
    let name = "launcherDownloadConfig.json";
    let invalid = || Error::Setup("cannot verify the launcher's texture versions");
    let Some(file) = files::open(root, name)? else {
        return if route == Route::Strict { Ok(None) } else { Err(invalid()) };
    };
    let bytes = files::read_bounded(file, 1024 * 1024)?;
    let (hd, uhd) = match route {
        Route::Strict => {
            let listing: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            let read = |key: &str| version(listing["bundles"][key]["version"].as_str()?);
            (read("HD"), read("UHD"))
        }
        Route::Kuro => {
            let listing: Listing = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
            (listing.bundles.hd.version, listing.bundles.uhd.version)
        }
    };
    let (a, b) = if folder == "HD" { (hd, uhd) } else { (uhd, hd) };
    if route == Route::Kuro && a.is_none() {
        return Err(invalid());
    }
    if let (Some(a), Some(b)) = (a, b) && a < b {
        return Err(Error::Setup("update this texture tier in the game's launcher"));
    }
    if route == Route::Strict {
        return Ok(None);
    }
    let meta = dir.dir_metadata()?;
    files::fingerprint(&(meta.dev(), meta.ino(), files::hash(&bytes))).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_is_case_insensitive_but_unambiguous() {
        let check = |args: &str| Game::Wuwa.requirements().validate(
            &args.split_whitespace().map(String::from).collect::<Vec<_>>(),
        );
        check("-DX12 -krqlv=HD -extra").unwrap();
        for args in ["-dx11 -dx12 -krqlv=hd", "-dx12", "-krqlv=hd", "-dx12 -krqlv=sd -krqlv=hd"] {
            assert!(check(args).is_err());
        }
        Game::Zzz.requirements().validate(&["-force-d3d12".into()]).unwrap();
    }

    #[test]
    fn tier_needs_a_folder_and_must_not_be_behind() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("Client/Content/HD")).unwrap();
        let root = files::directory(temp.path()).unwrap();
        tier(&root, "HD", Route::Strict).unwrap();
        assert!(tier(&root, "UHD", Route::Strict).is_err());
        std::fs::write(temp.path().join("launcherDownloadConfig.json"),
            r#"{"bundles":{"HD":{"version":"1.9.9"},"UHD":{"version":"1.10.0"}}}"#).unwrap();
        assert!(tier(&root, "HD", Route::Strict).is_err());
    }
}
