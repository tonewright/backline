// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Backline's single-request native process interface.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use overtone_deploy::{Deployment, Edit, Error, Game, Intent, LaunchProfile, Result, Snapshot, Target};
use serde::Deserialize;
use serde_json::{Value, json};

const LIMIT: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    v: u32,
    id: String,
    request: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Operation {
    Capabilities,
    Register { selection: Target },
    Attach { target: String, selection: Target },
    Unregister { target: String },
    Status { target: String },
    Inspect { target: String },
    Resolve { game: Game, release: String, directory: PathBuf },
    Missing { game: Game, release: String },
    Stage { game: Game, release: String, directory: PathBuf },
    Eviction { game: Game, release: String },
    Evict { game: Game, release: String, revision: String },
    Collection { game: Game },
    Collect { game: Game, revision: String },
    Conflicts { game: Game, profile: LaunchProfile },
    Export { game: Game, release: String },
    Settings { target: String, edit: Edit },
    Configure { target: String, edit: Edit, revision: String },
    Plan { target: String, intent: Intent },
    Apply { target: String, intent: Intent, revision: String },
    Recover { target: String },
    Preflight { target: String, arguments: Vec<String> },
    PrepareStart { target: String, release: String, revision: String },
    PrepareCurrent { target: String, release: String },
    PrepareActivation { target: String, release: String, profile: LaunchProfile },
    BeginActivation { target: String, token: String, profile: LaunchProfile },
    BeginDispatch { target: String, token: String },
    Cancel { target: String, token: String },
    ReconcileCancelled { target: String, hold_revision: String, owner_stopped: bool },
    Observe { target: String, session: String },
}

fn execute(op: Operation) -> Result<Value> {
    use Operation::*;
    if matches!(op, Capabilities) {
        return Ok(json!({
            "version": env!("CARGO_PKG_VERSION"), "games": ["wuwa","zzz","example"],
            "placements": ["game_local", "managed_external"], "activation": [1],
            "collection": true, "conflicts": true, "external_dispatch": true,
            "preflight": true, "missing": true, "settings": true, "attach": true, "migration": true,
            "eviction": true, "external_owner": true,
            "network": false, "elevation": false, "export": true,
        }));
    }
    if let Conflicts { game, profile } = op {
        return Ok(json!({"conflicts":profile.conflicts(game)?}));
    }
    let store = Deployment::open_user()?;
    Ok(match op {
        Capabilities | Conflicts { .. } => unreachable!(),
        Collection { game } => json!(store.collection(game)?),
        Collect { game, revision } => {
            store.collect(game, &revision)?;
            json!({})
        }
        Attach { target, selection } => json!({"target":store.target(&target)?.attach(selection)?.id()}),
        Register { selection } => json!({"target": store.register(selection)?.id()}),
        Unregister { target } => {
            store.target(&target)?.unregister()?;
            json!({})
        }
        Inspect { target } => json!(store.target(&target)?.inspect()?),
        Status { target } => json!(store.target(&target)?.status(&Snapshot::capture())?),
        Resolve { game, release, directory } => json!(store.resolve(game, &release, &directory)?),
        Missing { game, release } => json!({"artifacts":store.missing(game, &release)?}),
        Stage { game, release, directory } => json!(store.stage(game, &release, &directory)?),
        Eviction { game, release } => json!(store.eviction(game, &release)?),
        Evict { game, release, revision } => {
            store.evict(game, &release, &revision)?;
            json!({})
        }
        Export { game, release } => json!({"directory": store.export(game, &release)?}),
        Settings { target, edit } => json!(store.target(&target)?.settings(edit)?),
        Configure { target, edit, revision } => {
            json!({"changed":store.target(&target)?.configure(edit, &revision)?})
        }
        Plan { target, intent } => {
            let plan = store.target(&target)?.plan(intent)?;
            json!({"ready":plan.ready(), "changed":plan.changed(), "preview":plan})
        }
        Apply { target, intent, revision } => json!(store.target(&target)?.apply(intent, &revision)?),
        Recover { target } => {
            store.target(&target)?.recover()?;
            json!({})
        }
        Preflight { target, arguments } => {
            store.target(&target)?.preflight(&arguments)?;
            json!({})
        }
        PrepareStart { target, release, revision } => {
            json!(store.target(&target)?.prepare_start(&release, &revision)?)
        }
        PrepareCurrent { target, release } => json!(store.target(&target)?.prepare_current(&release)?),
        PrepareActivation { target, release, profile } => {
            json!(store.target(&target)?.prepare_activation(&release, &profile)?)
        }
        BeginActivation { target, token, profile } => dispatch(store.target(&target)?.begin_activation(&token, &profile)?),
        BeginDispatch { target, token } => dispatch(store.target(&target)?.begin_dispatch(&token)?),
        Cancel { target, token } => {
            store.target(&target)?.cancel(&token)?;
            json!({})
        }
        ReconcileCancelled { target, hold_revision, owner_stopped } => {
            if !owner_stopped {
                return Err(Error::Blocked);
            }
            store.target(&target)?.reconcile_cancelled(&hold_revision)?;
            json!({})
        }
        Observe { target, session } => json!({"activity":store.target(&target)?.observe(&session)?}),
    })
}

fn dispatch(sent: overtone_deploy::Dispatch) -> Value {
    json!({"dispatch_once":true, "session":sent.session})
}

fn exchange(bytes: &[u8]) -> (u8, Value) {
    let bad = || (2, json!({"v":1,"status":"error","code":"invalid_request"}));
    if bytes.len() as u64 > LIMIT {
        return bad();
    }
    let Ok(request) = serde_json::from_slice::<Request>(bytes) else { return bad() };
    let id = request.id;
    if request.v != 1 || id.is_empty() || id.chars().count() > 128 {
        return bad();
    }
    match execute(request.request) {
        Ok(result) => (0, json!({"v":1,"id":id,"status":"ok","result":result})),
        Err(e) => {
            let (exit, status) = match e {
                Error::Io(_) | Error::Record => (1, "error"),
                _ => (0, "refused"),
            };
            (exit, json!({"v":1,"id":id,"status":status,"code":e.code(),"message":e.to_string()}))
        }
    }
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(arg) = args.next() else {
        eprintln!("Usage: overtone-deploy rpc | --help | --version");
        return ExitCode::from(2);
    };
    if args.next().is_some() {
        return ExitCode::from(2);
    }
    if arg == "--version" {
        println!("Backline {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if arg == "--help" {
        println!(r#"overtone-deploy rpc
Read one UTF-8 JSON request from stdin. Write one JSON response to stdout.
Example: {{"v":1,"id":"1","request":{{"op":"capabilities"}}}}"#);
        return ExitCode::SUCCESS;
    }
    if arg != "rpc" {
        return ExitCode::from(2);
    }
    let mut input = Vec::new();
    if io::stdin().take(LIMIT + 1).read_to_end(&mut input).is_err() {
        return ExitCode::FAILURE;
    }
    let (exit, reply) = exchange(&input);
    if writeln!(io::stdout().lock(), "{reply}").is_err() {
        return ExitCode::FAILURE;
    }
    ExitCode::from(exit)
}

#[test]
fn published_operations_deserialize_with_their_documented_fields() {
    let schema: Value = serde_json::from_str(include_str!("../docs/request.schema.json")).unwrap();
    let variants = schema["properties"]["request"]["oneOf"].as_array().unwrap();
    for variant in variants {
        let mut op = json!({});
        for key in variant["required"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()) {
            op[key] = match key {
                "op" => variant["properties"]["op"]["const"].clone(),
                "owner_stopped" => json!(true),
                "intent" => json!({"action":"remove"}),
                "arguments" => json!([]),
                "profile" => json!({"arguments":[], "tools":[]}),
                "selection" => json!({"game":"example","root":"/game","library":"/mods","environment":{"kind":"windows"}}),
                "edit" => json!("paths"),
                "game" => json!("example"),
                _ => json!("demo"),
            };
        }
        serde_json::from_value::<Operation>(op).unwrap();
    }
}
