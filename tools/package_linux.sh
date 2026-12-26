#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

# Build from the same Git archive shipped with the CLI. Never package local state or publisher files.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
[[ $(uname -sm) == 'Linux x86_64' ]] || { echo "Use a native Linux x86_64 build host" >&2; exit 1; }
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
name=backline-linux-x86_64
package="$scratch/$name"
mkdir -p "$package/source/.cargo" target/dist
revision=$(git rev-parse HEAD)
git archive "$revision" | tar -xf - -C "$package/source"
target=${CARGO_TARGET_DIR:-"$PWD/target"}
target=$(realpath -m "$target")
(
    cd "$package/source"
    cargo vendor --locked --versioned-dirs dependencies > .cargo/config.toml
    CARGO_HOME="$scratch/empty" cargo build --frozen --release --target-dir "$target" --bin overtone-deploy
)
install -m 755 "$target/release/overtone-deploy" "$package/overtone-deploy"
printf '%s\n' "$revision" > "$package/REVISION"
cp "$package"/source/{LICENSE,NOTICES.md} "$package/"
tar -C "$scratch" -czf "target/dist/$name.tar.gz" "$name"
(
    cd target/dist
    sha256sum "$name.tar.gz" > "$name.sha256"
    sha256sum --check "$name.sha256"
    mkdir "$scratch/unpacked"
    tar -xzf "$name.tar.gz" -C "$scratch/unpacked"
    cd "$scratch/unpacked/$name"
    (cd source && CARGO_HOME="$scratch/empty" cargo metadata --format-version 1 --frozen > /dev/null)
    ./overtone-deploy --version
    python3 -B source/examples/managed.py ./overtone-deploy
)
