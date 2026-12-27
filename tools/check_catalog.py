# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Exercise the two catalog verifiers on inert bytes without changing either checkout."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
STAGEHAND = "e3e747c7169e6da0acf904a7b3c917168711ddc4"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stagehand", type=Path)
    args = parser.parse_args()
    parent = ROOT / "target"
    parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=parent, prefix="catalog-") as work:
        dest = Path(work)
        for folder in ["src", "tests/fixtures", "benches"]:
            shutil.copytree(ROOT / folder, dest / folder)
        for name in ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml"]:
            shutil.copyfile(ROOT / name, dest / name)
        # Read only committed verifier source. The dev dependency and test key stay in this copy.
        for name in ["Cargo.toml", "src/lib.rs"]:
            file = dest / "index" / name
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(subprocess.check_output(
                ["git", "show", f"{STAGEHAND}:crates/index/{name}"], cwd=args.stagehand))
        with (dest / "Cargo.toml").open("a", encoding="utf-8") as manifest:
            manifest.write('\n[dev-dependencies]\nstagehand-index = { path = "index", features = ["test-support"] }\n')
        with (dest / "tests/fixtures/one_way.rs").open("a", encoding="utf-8") as tests:
            tests.write('\n#[path = "catalog_exchange.rs"]\nmod catalog_exchange;\n')
        env = dict(os.environ, CARGO_TARGET_DIR=str(parent / f"catalog-test-{os.name}"), RUSTC_WRAPPER="")
        subprocess.run(["cargo", "test", "--offline", "--lib", "--", "one_way::accepted_catalog::",
                        "one_way::catalog_exchange::"], cwd=dest, env=env, check=True)


if __name__ == "__main__":
    main()
