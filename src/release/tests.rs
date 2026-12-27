// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use ring::signature::{Ed25519KeyPair, KeyPair};

use super::*;

fn signed(text: &str, game: Game) -> Result<Release> {
    let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
    let sig = hex::encode(pair.sign(text.as_bytes()).as_ref());
    let keys = [pair.public_key().as_ref().to_vec()];
    assert!(parse(b"other", &sig, &keys, false).is_err());
    assert!(parse(text.as_bytes(), &sig, &[], false).is_err());
    select(&parse(text.as_bytes(), &sig, &keys, false)?, game, "1", None)
}

fn index(files: &[&str]) -> String {
    let mut body = String::from(r#"format = 1
sequence = 12
expires = "2099-12-31"
[[release]]
product = "runtime"
version = "1"
contracts = { settings = 3 }
"#);
    for name in files {
        body.push_str(&format!(r#"
[[release.file]]
name = "{name}"
url = "https://example.invalid"
size = {}
sha256 = "{}"
machine = "windows-x86_64"
"#, name.len(), files::hash(name.as_bytes())));
    }
    body
}

#[test]
fn only_standalone_is_selected_even_with_legacy_assets() {
    let files = ["overtone-dxgi.dll", "overtone-d3d12.dll", "overtone-d3d12-runtime.dll",
                 "overtone-start.dll", "overtone.settings.json"];
    for game in [Game::Wuwa, Game::Zzz] {
        let release = signed(&index(&files), game).unwrap();
        assert_eq!(release.artifacts.len(), 3);
        assert_eq!(release.artifacts[2].name, files[2]);
        assert!(signed(&index(&files[..2]), game).is_err());
    }
    assert!(signed(&index(&files[..4]), Game::Wuwa).is_err());
    assert!(signed(&index(&files[..4]), Game::Zzz).is_ok());
}

#[test]
fn incompatible_metadata_fails_closed() {
    let body = index(&["overtone-d3d12-runtime.dll"]);
    for (from, to) in [
        ("2099", "2000"), ("format = 1", "format = 2"), ("settings = 3", "settings = 4"),
        ("windows-x86_64", "linux-x86_64"), ("contracts =", "withdrawn = true\ncontracts ="),
    ] {
        assert!(signed(&body.replace(from, to), Game::Zzz).is_err());
    }
}
