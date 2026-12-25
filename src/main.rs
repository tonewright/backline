// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Backline's single-request native process interface.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use overtone_deploy::{Deployment, Error, Game, Intent, Result, Snapshot, Target};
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
    Unregister { target: String },
    Status { target: String },
    Inspect { target: String },
    Resolve { game: Game, release: String, directory: PathBuf },
    Stage { game: Game, release: String, directory: PathBuf },
    Export { game: Game, release: String },
    Plan { target: String, intent: Intent },
    Apply { target: String, intent: Intent, revision: String },
    Recover { target: String },
    PrepareStart { target: String, release: String, revision: String },
    PrepareCurrent { target: String, release: String },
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
            "placements": ["game_local"], "external_dispatch": true,
            "network": false, "elevation": false, "export": true,
        }));
    }
    let store = Deployment::open_user()?;
    Ok(match op {
        Capabilities => unreachable!(),
        Register { selection } => json!({"target": store.register(selection)?.id()}),
        Unregister { target } => {
            store.target(&target)?.unregister()?;
            json!({})
        }
        Inspect { target } => json!(store.target(&target)?.inspect()?),
        Status { target } => json!(store.target(&target)?.status(&Snapshot::capture())?),
        Resolve { game, release, directory } => json!(store.resolve(game, &release, &directory)?),
        Stage { game, release, directory } => json!(store.stage(game, &release, &directory)?),
        Export { game, release } => json!({"directory": store.export(game, &release)?}),
        Plan { target, intent } => {
            let plan = store.target(&target)?.plan(intent)?;
            json!({"ready":plan.ready(), "changed":plan.changed(), "preview":plan})
        }
        Apply { target, intent, revision } => json!(store.target(&target)?.apply(intent, &revision)?),
        Recover { target } => {
            store.target(&target)?.recover()?;
            json!({})
        }
        PrepareStart { target, release, revision } => {
            json!(store.target(&target)?.prepare_start(&release, &revision)?)
        }
        PrepareCurrent { target, release } => json!(store.target(&target)?.prepare_current(&release)?),
        BeginDispatch { target, token } => {
            let sent = store.target(&target)?.begin_dispatch(&token)?;
            json!({"dispatch_once":true, "session":sent.session})
        }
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

fn exchange(bytes: &[u8]) -> (u8, Value) {
    let bad = || (2, json!({"v":1,"status":"error","code":"invalid_request"}));
    if bytes.len() as u64 > LIMIT {
        return bad();
    }
    let Ok(request) = serde_json::from_slice::<Request>(bytes) else { return bad() };
    let id = request.id;
    if request.v != 1 || id.is_empty() || id.len() > 128 {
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
