# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise the Windows v1 helper and Stagehand in a disposable local workspace."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
MODULES = ["overtone-start.dll", "overtone-dxgi.dll", "overtone-d3d12.dll", "overtone-d3d12-runtime.dll"]
SUPPORT = ["dxcompiler.dll", "overtone.settings.json"]


def replace(path, old, new):
    text = path.read_text(encoding="utf-8")
    if text.count(old) != 1:
        raise ValueError(f"review fixture adapter for {path.name}: {old}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def copy_file(source, dest):
    if not source.is_file() or source.resolve() != source.absolute():
        raise ValueError(f"expected a detached regular file: {source}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, dest)


def workspace(source, dest, snapshot):
    files = subprocess.check_output(["git", "ls-files", "-z", "--", "src", "tests", "crates/index",
                                     "Cargo.toml", "Cargo.lock", "README.md"], cwd=source)
    for name in files.decode().split("\0"):
        if name:
            copy_file(source / name, dest / name)
    manifest = dest / "Cargo.toml"
    entry, = [line for line in manifest.read_text().splitlines() if line.startswith("backline-deploy = ")]
    replace(manifest, entry, 'backline-deploy = { path = "../../.." }')
    assets = source / "target"
    target = dest / "target"
    copy_file(assets / "overtone-handoff.exe", target / "overtone-handoff.exe")
    for name in MODULES + SUPPORT + ["index.toml", "index.toml.sig"]:
        file = Path("copy-review/signed") / name
        copy_file(assets / file, target / file)
    if snapshot:
        for name in ["dxgi.dll", "d3d12.dll", "version.dll", *SUPPORT]:
            file = Path("copy-review/baseline/wuwa") / name
            copy_file(assets / file, target / file)


def adapt(dest):
    # The helper and Backline must see the same local home, including in the crash child.
    native = dest / "tests/native_wuwa.rs"
    transfer = dest / "tests/fixtures/transfer.rs"
    replace(native, '.prefix("native-wuwa-")', r'''.prefix(std::env::var("LAB_DIR").as_deref().unwrap_or("native-wuwa-"))
            .rand_bytes(if std::env::var_os("LAB_DIR").is_some() { 0 } else { 6 })''')
    replace(transfer, '.env("LOCALAPPDATA", home.path())', r'''.env("LAB_DIR", format!("native-wuwa-{}", home.path().file_name().unwrap().to_string_lossy()))
        .env("LOCALAPPDATA", scratch().join(format!("native-wuwa-{}", home.path().file_name().unwrap().to_string_lossy())))''')
    replace(transfer, '    let before = tx.inspect().unwrap();', r'''    assert_eq!(
        std::env::var_os("LOCALAPPDATA").unwrap(), lab.dir.path().as_os_str()
    );
    let adopt = Intent::Migrate { release: VERSION.into(), addons: vec![] };
    assert!(target.plan(adopt.clone()).is_err());
    let before = tx.inspect().unwrap();''')
    replace(transfer, '        tx.recover(&review, &approval).unwrap();', r'''        assert!(matches!(target.plan(adopt), Err(Error::HandoffUnfinished)));
        tx.recover(&review, &approval).unwrap();''')
    replace(transfer, '        tx.recover_claim(&claim, &approved).unwrap();', r'''        let pending = target.pending_deployment().unwrap().unwrap();
        assert_eq!(pending.target.as_deref(), Some(target.id()));
        assert_eq!(pending.revision.unwrap(), serde_json::to_value(&claim).unwrap()["deployment"]);
        assert!(matches!(target.recover_revision(&"0".repeat(64)), Err(Error::Stale)));
        tx.recover_claim(&claim, &approved).unwrap();''')
    replace(transfer, '    assert_eq!(tx.reconcile(&claim, &approved).unwrap(), Phase::Taken);', r'''    assert_eq!(tx.reconcile(&claim, &approved).unwrap(), Phase::Taken);
    let status = tx.inspect().unwrap().status;
    assert_eq!(status.phase, Phase::Taken);
    assert!(!status.writable);
    for (slot, source) in FILES {
        assert_eq!(fs::read(lab.bin.join(slot)).unwrap(), fs::read(signed().join(source)).unwrap());
    }''')
    replace(transfer, '    lab.apply(&lab.approve(Operation::RollbackLayout));', r'''    let runtime = lab.bin.join("d3d12.dll");
    let full = fs::read(signed().join("overtone-d3d12-runtime.dll")).unwrap();
    assert_eq!(fs::read(&runtime).unwrap(), full);
    let unchanged = lab.approve(Operation::Ensure { release: VERSION.into() });
    assert_eq!(native::apply(&lab.store, &lab.current, &unchanged, |_| panic!()).unwrap(), Outcome::Unchanged);
    fs::remove_file(&runtime).unwrap();
    lab.apply(&lab.approve(Operation::Repair));
    assert_eq!(fs::read(&runtime).unwrap(), full);
    lab.stage(&Operation::RollbackLayout);
    lab.apply(&lab.approve(Operation::RollbackLayout));
    for (slot, source) in FILES {
        assert_eq!(fs::read(lab.bin.join(slot)).unwrap(), fs::read(signed().join(source)).unwrap());
    }''')
    replace(transfer, '    assert_eq!(fs::read(&profile).unwrap(), preferences);', r'''    assert!(matches!(target.plan(Intent::Ensure { release: VERSION.into() }), Err(Error::OwnedElsewhere)));
    assert_eq!(fs::read(&profile).unwrap(), preferences);''')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stagehand", type=Path)
    parser.add_argument("--detached", action="store_true")
    parser.add_argument("--kuro", action="store_true", help="Run the synthetic Kuro trial with Stagehand c0acedd")
    args = parser.parse_args()
    if args.kuro and args.detached:
        parser.error("the Kuro trial uses synthetic inputs only")
    if os.name != "nt":
        parser.error("requires the Windows helper")
    stage = args.stagehand.resolve(strict=True)
    parent = ROOT / "target/ownership"
    parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent, prefix="suite-") as work:
        dest = Path(work)
        workspace(stage, dest, args.detached)
        if args.kuro:
            helper = dest / "target/overtone-handoff.exe"
            digest = hashlib.sha256(helper.read_bytes()).hexdigest()
            if digest != "65103feacb9f2638965ce364662dc1e34861479522cc74b79e33706d1675cd73":
                raise RuntimeError("expected the reviewed disposable v1 helper")
            transfer = dest / "tests/fixtures/transfer.rs"
            replace(transfer, "Command::new(adapter::helper())", 'Command::new(scratch().join("overtone-handoff.exe"))')
            with transfer.open("a", encoding="utf-8") as harness:
                harness.write("\n" + (ROOT / "tests/fixtures/stagehand.rs").read_text(encoding="utf-8"))
        else:
            adapt(dest)
        home = dest / "isolated"
        (home / "Roaming").mkdir(parents=True)
        env = os.environ.copy()
        env.setdefault("CARGO_HOME", str(Path.home() / ".cargo"))
        env.setdefault("RUSTUP_HOME", str(Path.home() / ".rustup"))
        env.update({k: str(home) for k in ("USERPROFILE", "HOME", "LOCALAPPDATA", "OVERTONE_HOME",
                                           "TEMP", "TMP", "XDG_DATA_HOME", "XDG_STATE_HOME")})
        env.update(APPDATA=str(home / "Roaming"), XDG_CONFIG_HOME=str(home / "Roaming"),
                   RUSTC_WRAPPER="", CARGO_TARGET_DIR=str(parent / "stage-build"))
        for key in ("STAGEHAND_TRANSFER_CASE", "LAB_DIR", "STAGEHAND_DISPOSABLE_USER"):
            env.pop(key, None)
        tree = subprocess.check_output(["cargo", "tree", "--offline", "-p", "backline-deploy",
                                        "--depth", "0"], cwd=dest, env=env, text=True)
        print(tree, flush=True)
        if str(ROOT) not in tree:
            raise RuntimeError("expected local Backline")
        cases = ["kuro_trial"] if args.kuro else ["ownership_roundtrip"]
        for case in cases + (["detached_copy"] if args.detached else []):
            result = subprocess.run(
                ["cargo", "test", "--offline", "--locked", "--test", "native_wuwa", "--", "--exact",
                 "transfer::" + case, "--ignored", "--nocapture"],
                cwd=dest, env=env, stdout=subprocess.PIPE, text=True,
            )
            print(result.stdout, flush=True)
            result.check_returncode()
            if "test result: ok. 1 passed" not in result.stdout:
                raise RuntimeError(f"expected exactly one passing test for {case}")


if __name__ == "__main__":
    main()
