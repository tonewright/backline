// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

// Included only in the scratch Stagehand transfer harness by tools/check_handoff.py.
#[test]
#[ignore = "requires signed lab inputs and the disposable v1 helper"]
fn kuro_trial() {
    use stagehand::backline::{Activity, Edit, GraphicsSelection};

    if home::spawned() {
        return;
    }
    let lab = Lab::new();
    let binding = lab.store.target(&lab.current.id).unwrap();
    let root = &lab.current.target.root;
    for name in ["HD", "UHD"] {
        fs::create_dir_all(root.join("Client/Content").join(name)).unwrap();
    }
    fs::write(root.join("launcherDownloadConfig.json"),
        r#"{"bundles":{"HD":{"version":"4.0.0"},"UHD":{"version":"4.0.0"}}}"#).unwrap();
    let edit = binding.settings(Edit::Paths).unwrap();
    binding.configure(edit.edit, &edit.revision).unwrap();
    let profile = home::root().join("Roaming/Overtone/settings.ini");
    let settings = fs::read(&profile).unwrap();
    legacy(&lab, false);
    let origin = lab.bin.join("overtone-chain/kept/game/dxcompiler.dll");
    fs::create_dir_all(origin.parent().unwrap()).unwrap();
    fs::write(origin, b"game compiler").unwrap();
    fs::create_dir_all(root.join("Client/Config")).unwrap();
    fs::write(root.join("Client/Config/UserEngine.ini"), "[ConsoleVariables]\r\n").unwrap();
    let tx = Transfer {
        store: &lab.store, selection: &pending(&lab), writers: &inventory(),
        helper: &Program { base: lab.dir.path(), lose_reply: Cell::new(false) },
    };
    let original = serde_json::to_value(tx.inspect().unwrap().files).unwrap();
    let args = ["-krqlv=uhd".into()];
    assert!(binding.preflight(&args).is_err());
    let route = binding.preflight_external(&args).unwrap();
    assert_eq!(route.graphics, GraphicsSelection::ImplicitUnconfirmed);
    let package = Package::stage(&lab.store, VERSION, &signed()).unwrap();
    let source = lab.store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let signed_runtime = serde_json::to_value(source.stage(VERSION, &signed()).unwrap()).unwrap();
    let release = tx.release(&package, vec![]).unwrap();
    let reviewed = persist(&lab, &(release.revision().unwrap(), route, signed_runtime));
    assert_eq!(binding.preflight_external(&args).unwrap(), reviewed.1);
    assert_eq!(serde_json::to_value(source.stage(VERSION, &signed()).unwrap()).unwrap(), reviewed.2);
    tx.apply(&release, &reviewed.0, Some(&package)).unwrap();
    let claim = tx.claim(&release, &package).unwrap();
    assert_eq!(binding.preflight_external(&args).unwrap(), reviewed.1);
    assert_eq!(tx.apply_claim(&release, &package, &claim.revision().unwrap(), |_| true).unwrap(), Phase::Taken);
    lab.stage(&MIGRATE);
    lab.apply(&lab.approve(MIGRATE));
    assert_eq!(fs::read(lab.bin.join("d3d12.dll")).unwrap(),
        fs::read(signed().join("overtone-d3d12-runtime.dll")).unwrap());
    assert!(!lab.bin.join("dxgi.dll").exists() && !lab.bin.join("version.dll").exists());
    let owner = tx.inspect().unwrap().status;
    assert_eq!(owner.phase, Phase::Taken);
    assert!(!owner.writable);
    assert_eq!(binding.preflight_external(&args).unwrap(), reviewed.1);
    let undo = game::plan(&lab.store, &lab.current, Operation::RollbackLayout).unwrap();
    native::checkpoint(&undo).unwrap();
    let rollback = &undo.deployment.as_ref().unwrap().revision;
    let reservation = binding.prepare_external_trial(VERSION, &reviewed.1, rollback).unwrap();
    let dispatch = binding.begin_external_trial(&reservation.token, &args).unwrap();
    let (state, snapshot) = binding.observe_with_snapshot(&dispatch.session).unwrap();
    assert_eq!(state, Activity::Unknown);
    assert!(binding.plan(Intent::RollbackLayout).is_err());
    let hold = binding.status(&snapshot).unwrap().hold_revision.unwrap();
    binding.reconcile_cancelled(&hold).unwrap();
    lab.apply(&lab.approve(Operation::RollbackLayout));
    for (name, asset) in FILES {
        assert_eq!(fs::read(lab.bin.join(name)).unwrap(), fs::read(signed().join(asset)).unwrap());
    }
    lab.apply(&lab.approve(remove()));
    assert_eq!(fs::read(lab.bin.join(COMPILER)).unwrap(), b"game compiler");
    return_saved(&tx);
    assert_eq!(serde_json::to_value(tx.inspect().unwrap().files).unwrap(), original);
    assert_eq!(fs::read(profile).unwrap(), settings);
    lab.check_preserved_files();
}
