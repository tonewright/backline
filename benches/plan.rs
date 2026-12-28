// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! End-to-end public API costs on a local disposable installation.

use std::ffi::OsString;
use std::fs;
use std::hint::black_box;
use std::time::{Duration, Instant};

use backline_deploy::{Deployment, Environment, Error, Game, Intent, Placement, Snapshot, Target};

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

fn discovery() {
    const FOLDERS: usize = 1_000;
    const MATCH_EVERY: usize = 20;
    let expected = FOLDERS.div_ceil(MATCH_EVERY);
    let names: Vec<_> = (0..FOLDERS).map(|i| OsString::from(if i % MATCH_EVERY == 0 {
        format!("Games WUTHERING Waves - {i}")
    } else {
        format!("Other Game Location {i}")
    })).collect();
    let hints = Game::Wuwa.discovery_hints().unwrap();
    // Compare the same entry names with the original Stagehand picker.
    let word = black_box("wuthering");
    measure("lowercase 1,000 folder names", 1000, || {
        let count = black_box(&names).iter().filter(|n| n.to_string_lossy().to_ascii_lowercase().contains(word)).count();
        assert_eq!(count, expected);
    });
    measure("filter 1,000 folder names", 1000, || {
        let count = black_box(&names).iter().filter(|n| hints.matches_folder_name(n)).count();
        assert_eq!(count, expected);
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    discovery();
    let scratch = tempfile::tempdir()?;
    let store = Deployment::open(scratch.path().join("state"))?;
    let root = scratch.path().join("game");
    let library = scratch.path().join("mods");
    fs::create_dir(&root)?;
    fs::create_dir(&library)?;
    fs::write(root.join("Backline-Example.exe"), "fixture")?;
    let install = store.register(Target {
        game: Game::Example, root: root.clone(), library: library.clone(),
        placement: Placement::GameLocal, environment: Environment::Windows,
    })?;
    store.source(Game::Example).stage("demo-1", scratch.path())?;
    let intent = Intent::Ensure { release: "demo-1".into() };
    let plan = install.plan(intent.clone())?;
    install.apply(intent, &plan.revision)?;
    let snapshot = Snapshot::capture();
    assert!(snapshot.problem().is_none());
    measure("live process snapshot", 50, || {
        let captured = Snapshot::capture();
        assert!(captured.problem().is_none());
        black_box(captured);
    });
    let names = (0..500).map(|id| format!("Task{id}.exe")).collect::<Vec<_>>();
    measure("build index from 500 names", 100, || {
        black_box(Snapshot::from_names(&names));
    });
    let small = root.join("backline-example.txt");
    measure("open and read six bytes", 100, || {
        black_box(fs::read(&small).unwrap());
    });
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
    for id in 0..1000 {
        fs::write(root.join(format!("unrelated-{id}")), "")?;
    }
    measure("preview with 1,000 neighbors", 30, || {
        assert!(!install.plan(Intent::Repair).unwrap().changed());
    });
    for id in 0..1000 {
        fs::remove_file(root.join(format!("unrelated-{id}")))?;
    }
    let bytes = vec![7; 64 * 1024 * 1024];
    measure("SHA-256 of 64 MiB in memory", 30, || {
        black_box(ring::digest::digest(&ring::digest::SHA256, black_box(&bytes)));
    });
    fs::write(&small, bytes)?;
    measure("detect 64 MiB changed occupant", 30, || {
        assert!(!install.plan(Intent::Repair).unwrap().ready());
    });
    measure("64 MiB plan then inspect", 30, || {
        assert!(!install.plan(Intent::Repair).unwrap().ready());
        assert!(install.inspect().unwrap().slots[0].drifted);
    });
    measure("64 MiB joint review", 30, || {
        let review = install.review(Intent::Repair).unwrap();
        assert!(!review.plan.ready() && review.inspection.slots[0].drifted);
    });
    let root = scratch.path().join("managed");
    fs::create_dir(&root)?;
    fs::write(root.join("Backline-Example.exe"), "fixture")?;
    let managed = store.register(Target {
        game: Game::Example, root: root.clone(), library,
        placement: Placement::ManagedExternal, environment: Environment::Windows,
    })?;
    managed.plan(Intent::Ensure { release: "demo-1".into() })?.apply(&managed)?;
    let profile = backline_deploy::LaunchProfile::default();
    measure("managed current preview", 30, || {
        assert!(!managed.plan(Intent::Repair).unwrap().changed());
    });
    measure("managed reserve and cancel", 30, || {
        let hold = managed.prepare_activation("demo-1", &profile).unwrap();
        managed.cancel(&hold.token).unwrap();
    });
    fs::write(root.join("dxgi.dll"), "other tool")?;
    measure("managed blocked reservation", 30, || {
        assert!(matches!(managed.prepare_activation("demo-1", &profile), Err(Error::Blocked)));
    });
    Ok(())
}
