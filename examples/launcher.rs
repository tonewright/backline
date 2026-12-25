// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exercise the public API without a game, external programs or runtime files.

use std::fs;

use overtone_deploy::{Deployment, Environment, Game, Intent, Placement, Target};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().join("game");
    let library = scratch.path().join("mods");
    fs::create_dir(&root)?;
    fs::create_dir(&library)?;
    fs::write(root.join("Backline-Example.exe"), b"fixture only")?;

    let store = Deployment::open(scratch.path().join("state"))?;
    let install = store.register(Target {
        game: Game::Example, root, library,
        placement: Placement::GameLocal, environment: Environment::Windows,
    })?;
    store.stage(Game::Example, "demo-1", scratch.path())?;
    let intent = Intent::Ensure { release: "demo-1".into() };
    let preview = install.plan(intent.clone())?;
    println!("{}", serde_json::to_string_pretty(&preview)?);
    let report = install.apply(intent, &preview.revision)?;
    println!("Installed generation {}", report.generation);

    let reservation = install.prepare_current("demo-1")?;
    // A real owner calls begin_dispatch once, starts the client and polls observe.
    // The example has no game to start, so it withdraws before dispatch.
    install.cancel(&reservation.token)?;
    let remove = install.plan(Intent::Remove)?;
    install.apply(Intent::Remove, &remove.revision)?;
    install.unregister()?;
    println!("Restored the original installation.");
    Ok(())
}
