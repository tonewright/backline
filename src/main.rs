// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Backline's single-request native process interface.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use backline_deploy::{Deployment, Edit, Error, Game, Intent, LaunchProfile, PresentationIdentity,
                      Placement, Result, RuntimeLayout, Snapshot, Target};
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
    Lookup { game: Game, root: PathBuf },
    Registration { target: String },
    PreviewActivation { target: String, profile: LaunchProfile },
    Register { selection: Target },
    ReviewRegistration { selection: Target },
    RegisterReviewed { selection: Target, revision: String },
    Retirement { target: String },
    Retire { target: String, revision: String },
    Reactivate { target: String, revision: String },
    PendingDeployment { target: String },
    RecoverRevision { target: String, revision: String },
    Attach { target: String, selection: Target },
    Unregister { target: String },
    Status { target: String },
    Inspect { target: String },
    Resolve {
        #[serde(default, deserialize_with = "layout")]
        layout: Option<RuntimeLayout>,
        game: Game, release: String, directory: PathBuf,
    },
    Missing {
        #[serde(default, deserialize_with = "layout")]
        layout: Option<RuntimeLayout>,
        game: Game, release: String,
    },
    Stage {
        #[serde(default, deserialize_with = "layout")]
        layout: Option<RuntimeLayout>,
        game: Game, release: String, directory: PathBuf,
    },
    Eviction {
        #[serde(default, deserialize_with = "layout")]
        layout: Option<RuntimeLayout>,
        game: Game, release: String,
    },
    Evict {
        #[serde(default, deserialize_with = "layout")]
        layout: Option<RuntimeLayout>,
        game: Game, release: String, revision: String,
    },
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
    PrepareBoundActivation {
        target: String, release: String, profile: LaunchProfile, presentation: PresentationIdentity,
    },
    BeginBoundActivation {
        target: String, token: String, profile: LaunchProfile, presentation: PresentationIdentity,
    },
    BeginDispatch { target: String, token: String },
    Cancel { target: String, token: String },
    ReconcileCancelled { target: String, hold_revision: String, owner_stopped: bool },
    Observe { target: String, session: String },
}

fn layout<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<Option<RuntimeLayout>, D::Error> {
    RuntimeLayout::deserialize(input).map(Some)
}

fn execute(op: Operation) -> Result<Value> {
    use Operation::*;
    if matches!(op, Capabilities) {
        let mut layouts = json!({});
        for &game in Game::ALL {
            let supported = game.runtime_layouts(Placement::GameLocal);
            if !supported.is_empty() {
                let key = json!(game);
                layouts[key.as_str().ok_or(Error::Record)?] = json!(supported);
            }
        }
        return Ok(json!({
            "version": env!("CARGO_PKG_VERSION"), "games": Game::ALL,
            "placements": ["game_local", "managed_external"], "activation": [1],
            "game_local_layouts": layouts,
            "retirement": [1], "pending_deployment": true,
            "presentation": [1], "lookup": true,
            "collection": true, "conflicts": true, "external_dispatch": true,
            "preflight": true, "missing": true, "settings": true, "attach": true,
            "eviction": true,
            "network": false, "elevation": false, "export": true,
        }));
    }
    if let Conflicts { game, profile } = op {
        return Ok(json!({"conflicts":profile.conflicts(game)?}));
    }
    let store = Deployment::open_user()?;
    Ok(match op {
        Capabilities | Conflicts { .. } => unreachable!(),
        Lookup { game, root } => {
            let guard = store.lookup_guarded(game, root)?;
            json!({"directory_identity":guard.directory_identity(), "bindings":guard.bindings()})
        }
        Registration { target } => json!(store.target(&target)?.read_guard()?.registration()?),
        PreviewActivation { target, profile } => {
            json!(store.target(&target)?.read_guard()?.preview_activation(&profile)?)
        }
        Collection { game } => json!(store.collection(game)?),
        Collect { game, revision } => {
            store.collect(game, &revision)?;
            json!({})
        }
        Attach { target, selection } => json!({"target":store.target(&target)?.attach(selection)?.id()}),
        Register { selection } => json!({"target": store.register(selection)?.id()}),
        ReviewRegistration { selection } => json!(store.review_registration(&selection)?),
        RegisterReviewed { selection, revision } => json!({"target": store.register_reviewed(selection, &revision)?.id()}),
        Retirement { target } => json!(store.target(&target)?.retirement()?),
        Retire { target, revision } => {
            store.target(&target)?.retire(&revision)?;
            json!({})
        }
        Reactivate { target, revision } => {
            store.target(&target)?.reactivate(&revision)?;
            json!({})
        }
        PendingDeployment { target } => json!({"pending": store.target(&target)?.pending_deployment()?}),
        RecoverRevision { target, revision } => {
            store.target(&target)?.recover_revision(&revision)?;
            json!({})
        }
        Unregister { target } => {
            store.target(&target)?.unregister()?;
            json!({})
        }
        Inspect { target } => json!(store.target(&target)?.inspect()?),
        Status { target } => json!(store.target(&target)?.status(&Snapshot::capture())?),
        Resolve { game, layout, release, directory } => json!(store.source(game, layout)?.resolve(&release, &directory)?),
        Missing { game, layout, release } => json!({"artifacts":store.source(game, layout)?.missing(&release)?}),
        Stage { game, layout, release, directory } => json!(store.source(game, layout)?.stage(&release, &directory)?),
        Eviction { game, layout, release } => json!(store.source(game, layout)?.eviction(&release)?),
        Evict { game, layout, release, revision } => {
            store.source(game, layout)?.evict(&release, &revision)?;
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
        PrepareBoundActivation { target, release, profile, presentation } => {
            json!(store.target(&target)?.prepare_bound_activation(&release, &profile, &presentation)?)
        }
        BeginBoundActivation { target, token, profile, presentation } => {
            dispatch(store.target(&target)?.begin_bound_activation(&token, &profile, &presentation)?)
        }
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

fn dispatch(sent: backline_deploy::Dispatch) -> Value {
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
        eprintln!("Usage: backline rpc | --help | --version");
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
        println!(r#"backline rpc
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
                "presentation" => json!({"v":1, "sha256":"ab".repeat(32)}),
                "selection" => json!({"game":"example","root":"/game","library":"/mods","environment":{"kind":"windows"}}),
                "edit" => json!("paths"),
                "game" => json!("example"),
                _ => json!("demo"),
            };
        }
        serde_json::from_value::<Operation>(op).unwrap();
    }
}

#[test]
fn the_cli_and_request_schema_cover_the_trusted_catalog() {
    let schema: Value = serde_json::from_str(include_str!("../docs/request.schema.json")).unwrap();
    let capabilities = execute(Operation::Capabilities).unwrap();
    let mut games = capabilities["games"].as_array().unwrap().clone();
    assert_eq!(capabilities["games"], json!(["wuwa", "zzz", "example"]));
    games.sort_by_key(Value::to_string);
    assert_eq!(json!(games), schema["$defs"]["game"]["enum"]);
    assert_eq!(capabilities["game_local_layouts"].as_object().unwrap().len(), 2);
    assert!(capabilities["game_local_layouts"].get("example").is_none());
    for game in ["wuwa", "zzz"] {
        assert_eq!(capabilities["game_local_layouts"][game], schema["$defs"]["layout"]["enum"]);
    }
    let mut actions: Vec<_> = schema["$defs"]["intent"]["oneOf"].as_array().unwrap().iter()
        .map(|v| v["properties"]["action"]["const"].as_str().unwrap()).collect();
    actions.sort_unstable();
    assert_eq!(actions, ["disable", "ensure", "install", "remove", "repair"]);
}

#[test]
fn explicit_layout_requests_are_typed_and_defaults_stay_available() {
    let capabilities = execute(Operation::Capabilities).unwrap();
    assert_eq!(capabilities["game_local_layouts"]["wuwa"], json!(["standalone"]));
    assert_eq!(capabilities["game_local_layouts"]["zzz"], json!(["standalone"]));
    let mut op = json!({"op":"missing", "game":"wuwa", "release":"1"});
    assert!(matches!(serde_json::from_value::<Operation>(op.clone()), Ok(Operation::Missing { layout: None, .. })));
    op["layout"] = json!("standalone");
    assert!(matches!(serde_json::from_value::<Operation>(op.clone()),
                     Ok(Operation::Missing { layout: Some(RuntimeLayout::Standalone), .. })));
    for bad in [json!("proxy"), json!("other"), Value::Null] {
        op["layout"] = bad;
        assert!(serde_json::from_value::<Operation>(op.clone()).is_err());
    }
    let fresh = json!({"action":"install","layout":"standalone","release":"1"});
    assert_eq!(json!(serde_json::from_value::<Intent>(fresh.clone()).unwrap()), fresh);
    for intent in [
        json!({"action":"set_addon","proxy":"dxgi","enabled":false}),
        json!({"action":"install","layout":"proxy","release":"1"}),
        json!({"action":"migrate_layout","layout":"standalone"}),
        json!({"action":"rollback_layout"}),
        json!({"action":"migrate","release":"1","addons":[]}),
        json!({"action":"delegate","owner":"other"}),
        json!({"action":"reclaim","owner":"other"}),
    ] {
        assert!(serde_json::from_value::<Intent>(intent).is_err());
    }
}
