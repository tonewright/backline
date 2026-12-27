// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Used only by tools/check_catalog.py in a disposable copy.

use ring::signature::KeyPair;
use stagehand_index::{Stamp, fixture};

use super::*;

fn document(sequence: u64) -> String {
    catalog(sequence).replace("version = \"1\"", "version = \"1.0.0\"")
        .replace("version = \"2\"", "version = \"2.0.0\"")
        .replace("contracts =", "commit = \"fixture\"\npublished = \"2026-01-01\"\ncontracts =")
}

#[test]
fn stagehand_reverifies_backline_after_selection_and_refusal() {
    let f = Fixture::new(Game::Wuwa);
    let dir = f.temp.path();
    let store = &f.install.store;
    let source = store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let key = signer();
    let public = key.public_key().as_ref();
    f.publish(&document(41));
    let selected = source.resolve("1.0.0", dir).unwrap();
    let accepted = store.accepted_catalog().unwrap().unwrap();
    let (bytes, signature) = accepted.signed();
    let index = fixture(bytes, signature, &[], public).unwrap();
    assert!(fixture(&bytes[..bytes.len() - 1], signature, &[], public).is_err());
    let stamp = Stamp { sequence: accepted.sequence(), digest: accepted.digest().into() };
    assert_eq!(index.stamp(), &stamp);
    let row = index.releases().find(|r| r.version == selected.version()).unwrap();
    let bound = source.at_catalog(&accepted);
    for file in bound.missing(selected.version()).unwrap() {
        let data = if file.name == "dxcompiler.dll" {
            COMPILER.to_vec()
        } else {
            let asset = row.files.iter().find(|a| a.name == file.name).unwrap();
            assert_eq!(asset.machine.as_deref(), Some("windows-x86_64"));
            assert_eq!((&asset.sha256, Some(asset.size), &asset.url), (&file.sha256, file.size, &file.url));
            let data = package(&file.name, "1").into_bytes();
            asset.check(&data).unwrap();
            data
        };
        fs::write(dir.join(file.name), data).unwrap();
    }
    assert_eq!(bound.stage(selected.version(), dir).unwrap(), selected);
    let other = document(41) + "# competing signed copy\n";
    let signature = hex::encode(key.sign(other.as_bytes()).as_ref());
    let floors = [stamp];
    assert!(matches!(fixture(other.as_bytes(), &signature, &floors, public), Err(stagehand_index::Error::Replay)));
    f.publish(&other);
    assert!(source.resolve(selected.version(), dir).is_err());
    f.publish(&document(42).replace("contracts =", "withdrawn = true\ncontracts ="));
    assert!(source.resolve(selected.version(), dir).is_err());
    assert!(matches!(bound.stage(selected.version(), dir), Err(Error::Stale)));
    let newest = store.accepted_catalog().unwrap().unwrap();
    let (bytes, signature) = newest.signed();
    let withdrawn = fixture(bytes, signature, &floors, public).unwrap();
    assert_eq!(withdrawn.stamp().sequence, 42);
    assert_eq!(withdrawn.stamp().digest, newest.digest());
    assert_eq!(withdrawn.releases().count(), 0);
    assert_eq!(Stamp::reconcile([index.stamp(), withdrawn.stamp()]).unwrap(), Some(withdrawn.stamp()));
}
