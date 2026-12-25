// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end public API costs on a local disposable installation.

use std::fs;
use std::hint::black_box;
use std::time::{Duration, Instant};

use overtone_deploy::{Deployment, Environment, Game, Intent, Placement, Snapshot, Target};

fn measure(label: &str, count: usize, mut run: impl FnMut()) {
    run();
    let mut samples = Vec::<Duration>::with_capacity(count);
    for _ in 0..count {
        let start = Instant::now();
        run();
        samples.push(start.elapsed());
    }
    samples.sort();
    println!("{label:<34} p50 {:>11?}  p95 {:>11?}  n={count}", samples[count / 2], samples[count * 95 / 100]);
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scratch = tempfile::tempdir()?;
    let store = Deployment::open(scratch.path().join("state"))?;
    let root = scratch.path().join("game");
    let library = scratch.path().join("mods");
    fs::create_dir(&root)?;
    fs::create_dir(&library)?;
    fs::write(root.join("Backline-Example.exe"), "fixture")?;
    let install = store.register(Target {
        game: Game::Example, root: root.clone(), library,
        placement: Placement::GameLocal, environment: Environment::Windows,
    })?;
    store.stage(Game::Example, "demo-1", scratch.path())?;
    let intent = Intent::Ensure { release: "demo-1".into() };
    let plan = install.plan(intent.clone())?;
    install.apply(intent, &plan.revision)?;
    let snapshot = Snapshot::capture();
    measure("status, reused snapshot", 100, || {
        black_box(install.status(&snapshot).unwrap());
    });
    measure("current preview, live snapshot", 30, || {
        assert!(!install.plan(Intent::Repair).unwrap().changed());
    });
    measure("reserve current and cancel", 30, || {
        let prepared = install.prepare_current("demo-1").unwrap();
        install.cancel(&prepared.token).unwrap();
    });
    fs::write(root.join("backline-example.txt"), vec![7; 64 * 1024 * 1024])?;
    measure("detect 64 MiB changed occupant", 30, || {
        assert!(!install.plan(Intent::Repair).unwrap().ready());
    });
    Ok(())
}
