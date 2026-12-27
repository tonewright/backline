// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Protocol rejection and dependency-free discovery.

use std::io::Write;
use std::process::{Command, Stdio};

fn exchange(input: &[u8]) -> (i32, serde_json::Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_backline"))
        .arg("rpc").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let output = child.wait_with_output().unwrap();
    (output.status.code().unwrap(), serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn handshake_requires_no_installation() {
    let (exit, reply) = exchange(br#"{"v":1,"id":"a","request":{"op":"capabilities"}}"#);
    assert_eq!(exit, 0);
    assert_eq!(reply["id"], "a");
    assert_eq!(reply["result"]["placements"], serde_json::json!(["game_local", "managed_external"]));
    assert_eq!(reply["result"]["activation"], serde_json::json!([1]));
    assert_eq!(reply["result"]["presentation"], serde_json::json!([1]));
    assert_eq!(reply["result"]["lookup"], true);
    for removed in ["custody", "migration", "external_owner"] {
        assert!(reply["result"].get(removed).is_none());
    }
    assert_eq!(reply["result"]["retirement"], serde_json::json!([1]));
    assert_eq!(reply["result"]["pending_deployment"], true);
}

#[test]
fn invalid_requests_are_never_actions() {
    for input in [
        "{}",
        r#"{"v":2,"id":"a","request":{"op":"capabilities"}}"#,
        r#"{"v":1,"id":"a","id":"b","request":{"op":"capabilities"}}"#,
        r#"{"v":1,"id":"a","request":{"op":"apply","target":"a","path":"other"}}"#,
        r#"{"v":1,"id":"a","request":{"op":"unknown"}}"#,
        r#"{"v":1,"id":"a","request":{"op":"status","target":"x","extra":0}}"#,
    ] {
        let (exit, reply) = exchange(input.as_bytes());
        assert_eq!(exit, 2, "{input}");
        assert_eq!(reply["code"], "invalid_request");
    }
}
