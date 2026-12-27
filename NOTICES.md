# Sources and notices

Cargo fetches [Prelude at `d9ef142`](https://github.com/tonewright/prelude/tree/d9ef14288bafd69f657bef7840d62d3bf32d5d23)
under [GPL-3.0-or-later](https://github.com/tonewright/prelude/blob/d9ef14288bafd69f657bef7840d62d3bf32d5d23/LICENSE).
[Cargo.toml](Cargo.toml) pins the full revision. The Linux archive includes dependency sources
and their license files under `source/dependencies/`.

The [verification keys and compiler pin](src/release.rs) and [compatibility numbers](src/contracts.toml)
reflect Overtone revision `178969508`. Recheck them against the publisher during each coordinated update.
This checkout excludes release binaries and game data.
See [Cargo.lock](Cargo.lock) for exact dependency versions.
