// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Run a complete Backline and Prelude session using only disposable files and a copy of this program.

use std::fs;
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use backline_deploy::{Deployment, Environment, Error, Game, Intent, Placement, Target, prelude};
use prelude::{Activity, Launch};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|arg| arg == "--demo-client") {
        return client(Path::new(&args.next().ok_or("missing stop signal path")?));
    }

    let scratch = tempfile::tempdir()?;
    let base = scratch.path();
    let root = base.join("game");
    let library = base.join("mods");
    fs::create_dir(&root)?;
    fs::create_dir(&library)?;
    fs::copy(std::env::current_exe()?, root.join("Backline-Example.exe"))?;
    let game = Game::Example;
    let environment = environment(base)?;
    let stop = base.join("stop");

    let store = Deployment::open(base.join("state"))?;
    let install = store.register(Target {
        game, root: root.clone(), library, environment: environment.clone(), placement: Placement::GameLocal,
    })?;
    let launch = {
        let _reader = install.read_guard()?;
        let files = game.description()?.at(&root)?;
        route(base, files, environment)?.arg("--demo-client").arg(&stop)
    };
    let version = "demo-1";
    store.source(game).stage(version, base)?;
    install.preflight(&[])?;
    let plan = install.plan(Intent::Ensure { release: version.into() })?;
    if !plan.ready() {
        return Err(Error::Blocked.into());
    }
    // This fixture approves its own plan. A launcher shows the steps and asks the player first.
    println!("Reviewed {:?}", plan.steps);
    let reservation = install.prepare_start(version, &plan.revision)?;
    let bound = match install.begin_launch(&reservation.token, launch) {
        Ok(bound) => bound,
        Err(error) => {
            // Cancellation only succeeds if the token was never consumed.
            install.cancel(&reservation.token)?;
            return Err(error.into());
        }
    };
    // A real owner saves bound.binding() privately here for restart recovery.
    let mut session = bound.start()?;

    let deadline = Instant::now() + Duration::from_secs(30);
    let mut signalled = false;
    loop {
        let (activity, snapshot) = install.observe_session(&mut session)?;
        if activity == Activity::Running && !signalled {
            let status = install.status(&snapshot)?;
            println!("Client running, generation {}", status.generation);
            assert!(matches!(install.plan(Intent::Remove), Err(Error::Held(_))));
            fs::write(&stop, [])?;
            signalled = true;
        }
        if activity == Activity::Idle {
            break;
        }
        if Instant::now() >= deadline {
            return Err("unresolved launch, never infer completion from a timeout".into());
        }
        // A short polling interval for this fixture only.
        sleep(Duration::from_millis(25));
    }
    // This fixture's dispatcher exits with the client. A real launcher can outlive it.
    if !session.wait_dispatcher()?.success() || !signalled {
        return Err("stand-in client failed".into());
    }
    drop(session);
    install.plan(Intent::Remove)?.apply(&install)?;
    install.unregister()?;
    println!("Client exited, hold cleared and original installation restored.");
    Ok(())
}

#[cfg(windows)]
fn environment(_: &Path) -> Result<Environment> {
    Ok(Environment::Windows)
}

#[cfg(windows)]
fn route(_: &Path, install: prelude::Install, _: Environment) -> Result<Launch> {
    Ok(Launch::windows(install))
}

#[cfg(target_os = "linux")]
fn environment(base: &Path) -> Result<Environment> {
    use std::os::unix::fs::symlink;

    let prefix = base.join("prefix");
    for folder in ["Roaming", "Local"] {
        fs::create_dir_all(prefix.join("drive_c/users/player/AppData").join(folder))?;
    }
    fs::create_dir(prefix.join("dosdevices"))?;
    symlink("../drive_c", prefix.join("dosdevices/c:"))?;
    symlink(base, prefix.join("dosdevices/g:"))?;
    Ok(Environment::Proton { prefix, guest_user: "player".into() })
}

#[cfg(target_os = "linux")]
fn route(base: &Path, install: prelude::Install, environment: Environment) -> Result<Launch> {
    use std::os::unix::fs::PermissionsExt;

    // These stand-ins run only the native demo.
    let Environment::Proton { prefix, .. } = environment else {
        return Err("select an existing prefix".into());
    };
    let distribution = base.join("distribution");
    fs::create_dir(&distribution)?;
    fs::write(distribution.join("proton"), [])?;
    let runner = base.join("umu-run");
    fs::write(&runner, "#!/bin/sh\nexec \"$@\"\n")?;
    fs::set_permissions(&runner, fs::Permissions::from_mode(0o700))?;
    Ok(Launch::umu(install, prelude::Prefix::open(&prefix)?, prelude::Umu::new(runner, distribution)))
}

fn client(stop: &Path) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !stop.try_exists()? {
        if Instant::now() >= deadline {
            return Err("owner did not signal the fixture to exit".into());
        }
        sleep(Duration::from_millis(10));
    }
    Ok(())
}
