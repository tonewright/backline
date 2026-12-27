# Test results and benchmarks

Tests ran on Windows x64 and Ubuntu x64 under WSL on 2026-12-27. They used no live game or runtime DLL.

## What we tested

| Test | Coverage |
| --- | --- |
| [External trials](../tests/fixtures/trial.rs) | Windows WuWa implicit UHD, explicit requests, stale evidence, exclusive holds, saved rollback and placement checks. ZZZ and Proton refuse trials. Direct Windows and UMU starts enforce both games' requirements. |
| [Custody](../tests/fixtures/ownership.rs) | Release validation, approval drift, interruption, recovery, retained originals and replacement quarantine |
| [Registration](../tests/fixtures/registration.rs) | Independent processes holding the v1 lock in both directions, concurrent registration and alias rejection |
| [WuWa layouts](../tests/fixtures/one_way.rs) | Test-signed Proxy and Standalone, exact rollback, upgrades, borrowed files, cache protection, tool conflicts and stale approvals |
| [ZZZ Standalone](../tests/fixtures/standalone_preview.rs) | Ready inventories, original restoration, borrowed support, optional schema, prior v2 approval, foreign occupants and last binding |
| [Interrupted transactions](../tests/fixtures/interruption.rs) | Reopen after each journal mark, temporary file sync or completed file change. Interrupt undo and check retained files before commit. |
| [Deployment](../tests/lifecycle.rs) | Install, update, repair, remove, export, stale approvals, changed files, aliases and hard links |
| [Guarded discovery](../tests/lifecycle/discovery.rs) | Shared Steam roots, registration exclusion, stale identity and nested links |
| [Managed runtimes](../tests/lifecycle/managed.rs) | Shared copies, rollback, disable, interrupted copies, cleanup, profile changes and tool conflicts |
| [Launch tracking](../tests/handoff.rs) | Changed command, reused recovery ID, wrong target, restart and clients exiting between polls |
| [Rust launcher](../examples/play.rs) | Native test client on both hosts. Linux uses real drive links and a simulated UMU runner. |
| [Game-local](../examples/external.py) and [external](../examples/managed.py) Python launchers | One CLI call per step. Windows runs loopback ping. Linux runs sleep. |

The Windows handoff test waits for the child to exit and disappear from the process list
before the first session poll. An unknown snapshot or a timeout fails the test.

A separate integration run on Ubuntu 24.04 used UMU-Proton 11.0-2e in non-Steam mode.
An inert Windows client read an external text file and manifest through its guest path,
answered a fresh challenge and exited. Its installation was mounted read-only. Prefix
setup reported a missing `amdxcffx64.dll`. The test exercised no graphics provider.

Unit tests cover signature rejection, incompatible releases, restoration order, lock contention
and journal recovery. See [the migration checklist](COMPATIBILITY.md) for live tests still needed.

Run `cargo test --locked --lib one_way` for the [layout matrix](ONE-WAY-IN.md).
Only the unit test binary accepts the fixture signer and inert compiler. Linux uses disposable
Proton drive links. These tests exercise file deployment without launching a runner or client.
They do not qualify gameplay or a specific published Standalone runtime.

## Check the ZZZ writer boundary

`cargo test --locked --offline --lib one_way` passed 46 tests on Windows
and 44 on Linux. The [ZZZ fixture](../tests/fixtures/standalone_preview.rs)
puts an unowned runtime in place after approval. Both matching and different
bytes invalidate the original install plan and block a new one. The inventory
and receipt stay unchanged. These checks cover Backline only. Verify separately
that the shipping host has removed every legacy placement path.

The custody fixture checks that a pending WuWa-style release blocks
registration review and planning only for WuWa. On Backline `2783c42`,
`cargo test --locked --offline --test lifecycle discovery` passed five tests
on Windows and six on Linux, including cooperative guard contention.

A separate disposable Windows copy staged a signed ZZZ Standalone fixture,
planned removal and held a read guard. Applying returned `busy`. A direct
write of inert bytes to the fixture's `d3d12.dll` succeeded under the guard.
After dropping it, applying the old plan returned `stale` and preserved those
bytes. This simulated an independent writer. No legacy executable ran.
See the [host requirement](INTEGRATION.md#zzz-writer-exclusion).

## Verify catalog policy and recovery

The earlier discovery revision passed 115 tests on Windows and 122 on Linux including
eight doctests each. Source checks, Clippy, rustdoc, both Rust and Python
examples and the nine catalog checks passed. Disposable copies of Stagehand
`0ff1dd7e1b6bf9891f76ea5a227cc54f4efdf3fc` used a path dependency on Backline.
Each host passed eleven `products::tests` cases and two consumer tests covering
the empty catalog, Prelude handoff, custody capability and Stagehand's Standalone
install default for WuWa and ZZZ. Both layout images compiled through the
Backline re-export. No product setup executable or game was run.

In these disposable copies, the shared discovery and registration modules
used Backline capabilities in place of game ID checks. Seven selected parity
tests passed on Windows and five on Linux. They covered source priority,
ambiguity, incomplete surveys, Steam fallback and distinct routes, and the
fresh install default. Windows also covered Kuro and Epic records and denied
access. These checks leave the Stagehand checkout unchanged.

Run `cargo test --locked --offline --lib one_way` for the inert deployment
fixtures. The ZZZ tests reproduce the earlier v2 install approval, apply it
and check removal with an unowned DXGI file. The interruption tests reopen
the journal and recover by the approved revision. Linux also checks that
a shared removal has no preview until the second binding detaches.

For both games with legacy and explicit receipts, the missing compiler and
schema tests block repair and updates of borrowed files, invalidate prior
approvals and check the remaining bytes after removal. An unfinished custody
record blocks registration review and planning only for the game that uses
Overtone custody.

The moved target traversal, serialized slot names, destination basenames
and runtime layout variants match `27291a6`. The manifest, lockfile and CLI schema are unchanged.

Run `cargo test --locked --offline --lib malformed_journal` for the
[interrupted recovery fixture](../tests/fixtures/interruption.rs). A valid
second entry used to be undone before a bad first entry was refused. The
fixture now checks that the files and journal stay intact for an invalid
digest, an unsupported add-on and two proxy names on ZZZ. A valid journal
still restores the prior inventory. A separate test checks both legacy and
explicit Standalone receipts for invalid ownership.

The [chain tests](../src/chain.rs) distinguish a parked legacy tool from
an unexpected sibling during a custody transfer. Both readers reject linked
compiler backups. The CLI tests check the game list against the schema,
the order of legacy layouts and omission of the inert example from runtime
layouts. The [route tests](../src/route.rs) exercise malformed tier keys
on games with and without tier support.

## Verify the Prelude pin

Run `cargo tree --offline --locked -i prelude-launch` and
`cargo test --offline --locked --test handoff`. The [Linux case](../tests/handoff.rs)
uses a disposable wrapper whose shortened thread label matches the full client
name. The old pin recorded a false client sighting. With Prelude `d9ef142` the
label keeps the game busy and wrapper exit leaves the handoff unresolved.
A complete client name followed by a clean scan resolves it.

The pinned build passed 101 Windows tests and 107 Linux tests under Ubuntu
on WSL, including doctests. Clippy, rustdoc and the nine catalog checks passed
on both hosts. In disposable copies of Stagehand `2310484` on each host,
`cargo tree` confirmed a single Prelude dependency through Backline. A consumer
test used `stagehand::backline` to read an empty catalog and follow a simulated
wrapper, gap, client and exit. This covers the re-export and observation contract.
No game or product updater ran.

## Reconcile a catalog with Stagehand

Run `cargo test --locked --offline --lib accepted_catalog` in Backline for the
[store tests](../tests/fixtures/accepted_catalog.rs). Run
`python tools/check_catalog.py ../stagehand` for the same tests and an
[exchange with Stagehand](../tests/fixtures/catalog_exchange.rs). Use `python3`
on Linux. The script reads two files from the local Stagehand commit
`e3e747c7169e6da0acf904a7b3c917168711ddc4` and builds a disposable Backline
test copy offline. It needs cached dependencies. No helper, downloads, game
files, external signing keys or Stagehand worktree changes are needed.

The catalog run passed all nine tests on Windows and Linux (Ubuntu under WSL).
The original catalog revision passed 101 tests on Windows and 106 on Linux including
seven doctests each. Clippy, rustdoc and the Rust and Python examples passed
on both hosts. The Windows benchmark target compiled.

The nine tests cover absent and malformed state, contention, signed byte and
signature changes, wrong sequence and digest, missing objects, expiry, refusal,
withdrawal, equal-sequence conflict, stale staging and verification of the same
artifacts by both readers. The consumer verifier uses its fixture entry point.
The product updater, platform trust and live installation remain untested here.

## Verify routine manual Play

Run `cargo test --locked --offline --lib one_way::trial` for the
[route tests](../tests/fixtures/trial.rs). The Windows
[current binding fixtures](../tests/fixtures/current_play.rs) use a private
profile, test-signed inert bytes and simulated process observations. They cover
implicit SD and UHD, explicit DX12, edited options, changed profile and tier
data, custody drift, damaged files and backups, catalog advancement and
withdrawal. They check separate tokens, cancellation, delayed observation
and refusal of migrated bindings even when the saved rollback is damaged.
The [interruption tests](../tests/fixtures/interruption.rs) check pending journals.

The offline suites passed 118 tests on Windows and 122 on Linux under WSL,
including eight doctests on each. Clippy and rustdoc passed on both hosts.
A disposable Stagehand `664555935dc29b527ab2334df37155bc46d3d963` build
used a local Backline dependency and the unchanged Prelude pin. Both hosts
compiled the new API through Stagehand's re-export. Thirteen selected Windows
and ten Linux deployment, owner and discovery tests passed. This checks API
compatibility only. The hosts still need to integrate the new hold. There
was no launcher, game, live renderer or production release test for this route.

## Rehearse manual Kuro Play

On Windows run `python tools/check_handoff.py ../stagehand --kuro` with Stagehand
`c0acedd` and the [signed fixture inputs](CUSTODY.md#reproduce-on-windows).
This mode uses the recorded v1 helper digest and needs no detached game files.
It copies the consumer into a temporary workspace, points Cargo at this checkout
and adds a [boundary test](../tests/fixtures/stagehand.rs) to its transfer harness.
It uses Stagehand's Transfer and native operations with simulated writer inventory.
It exercises Backline's new route directly. Stagehand's execution adapter still
requires its own update and tests.

On 2026-12-27 the Windows fixture passed with signed version `26.1224.0`, sequence 68.
It reviewed implicit UHD with both bundles at 4.0.0, adopted Proxy, migrated, reserved,
dispatched, observed no client, reconciled, rolled back, removed and returned ownership.
Synthetic snapshots separately covered a delayed client and exit. The Rust suites
passed 93 tests on Windows and 98 on Linux including doctests. Clippy, rustdoc,
the Rust and Python examples and source checks passed. No real launcher, game,
renderer or mod drawing was exercised.

Initial parallel Linux runs reported intermittent `Busy` errors in unrelated
fixtures. The test harness now keeps registration child process creation apart
from other fixtures holding file locks. Five consecutive parallel library runs
and the full suite passed with the cross-process contention checks enabled.
Production locking is unchanged.

## Check a signed release

Use an authorized local copy of the signed index, detached signature and all required artifacts.
The [script](../tools/check_release.py) creates disposable installations.

```sh
cargo build --release --locked
python3 tools/check_release.py target/release/backline /path/to/import VERSION
```

On Windows use `python` and append `.exe` to the executable.

Both hosts passed with index sequence 68 and version `26.1224.0` for WuWa and ZZZ.
The test covered staging, profile setup, forced interruption, repeated recovery, repair,
compiler replacement, cancelled starts and removal. WuWa also checked tagged settings and
refusal of unapproved adoption. See [Stagehand validation](CUSTODY.md) for signed migration
and return with Overtone.

For external placement, the test checked each artifact, the manifest and applicable prefix
mapping. After disabling, removing and collecting the runtime, game files matched byte for byte.

## Measure local costs

The [plan benchmark](../benches/plan.rs) compares Stagehand's original
lowercase substring search with `DiscoveryHints::matches_folder_name`.
Each sample filters the same 1,000 in-memory names with 50 matches.
The optimized runs below took 1,000 samples per method. The new matcher
reads ASCII bytes directly and allocates no temporary strings.

| Host | Lowercase search p50 / p95 | Discovery hint p50 / p95 |
| --- | ---: | ---: |
| Windows x64 | 92.2 / 123.5 µs | 21.9 / 31.6 µs |
| Ubuntu x64 under WSL | 54.2 / 102.5 µs | 16.8 / 26.0 µs |

The comparison excludes directory enumeration, file verification and process
observation. It measures only the name filter.

The catalog comparison used separate optimized Windows builds of
`27291a6` and `da57d89`. The table shows the median of five run
medians per build for the disposable example, with 30 samples per run.

| Operation | Prior | Updated |
| --- | ---: | ---: |
| Current preview | 1.26 ms | 1.28 ms |
| Managed preview | 1.43 ms | 1.47 ms |
| Reserve current and cancel | 13.37 ms | 16.05 ms |

The reservation result was slower in this sample. Its run medians ranged
from 12.81 to 15.38 ms before and 13.21 to 18.97 ms after. The updated
current preview ranged from 1.13 to 9.87 ms. These timings include local
filesystem operations and process surveys. The comparison does not isolate
the cause of that variability or establish a game performance budget.

Run `cargo bench --locked --bench plan`. The [benchmark](../benches/plan.rs) warms each operation
once and uses temporary files on NTFS or WSL's ext4. The table shows median and 95th percentile.
It excludes CLI startup, real release parsing and actual DLLs. The 64 MiB file test measures
rejection of a changed file.

| Operation | Windows p50 / p95 | WSL p50 / p95 |
| --- | ---: | ---: |
| Live process snapshot, 50 trials | 243 / 336 µs | 46 / 74 µs |
| Index 500 supplied names, 100 trials | 75 / 87 µs | 25 / 26 µs |
| Open and read six bytes, 100 trials | 79 / 124 µs | 1.01 / 1.12 µs |
| Status using a shared snapshot, 100 trials | 348 / 454 µs | 5.10 / 5.43 µs |
| Current preview including process scan, 30 trials | 2.71 / 2.92 ms | 72 / 88 µs |
| Reserve current and cancel, 30 trials | 15.39 / 16.84 ms | 21.54 / 25.14 ms |
| Current preview with 1,000 adjacent files, 30 trials | 3.26 / 3.43 ms | 243 / 411 µs |
| SHA-256 of 64 MiB in memory, 30 trials | 25.92 / 26.45 ms | 27.84 / 28.93 ms |
| Detect a 64 MiB changed occupant, 30 trials | 53.70 / 63.34 ms | 32.90 / 35.90 ms |

Before the [Prelude collector update](https://github.com/tonewright/prelude/blob/d9ef14288bafd69f657bef7840d62d3bf32d5d23/docs/COST.md),
Windows medians were 25.92 ms for a snapshot, 27.41 ms for preview and 42.48 ms for reservation
and cancellation.
Locks and receipts also changed. Use Prelude's paired test to isolate the collector.

Reuse the snapshot from `observe_session` or `observe_with_snapshot` for status displays.
Keep file inspection off the UI thread. Always take a fresh observation before writing.

## Managed placement comparison

We alternated builds of `7eb3f5e` and the managed implementation on each host. Each figure is
the median of three run medians. Compare columns within this table. Other builds were active.

| Operation | Windows before / after | WSL before / after |
| --- | ---: | ---: |
| Shared-snapshot status | 404 / 384 µs | 12.26 / 12.30 µs |
| Current preview | 3.17 / 3.16 ms | 185 / 168 µs |
| Reserve current and cancel | 27.91 / 20.06 ms | 31.57 / 28.91 ms |
| Managed external preview | new / 4.29 ms | new / 153 µs |
| Managed external reserve and cancel | new / 36.21 ms | new / 23.62 ms |
| Managed external reservation blocked by a proxy | new / 8.19 ms | new / 172 µs |

The original operations showed no consistent slowdown. Windows baseline reservation medians
ranged from 17.97 to 38.98 ms. These samples cannot establish a speedup or predict tail latency.

Managed launches verify the inventory, manifest and files at reservation and again at dispatch.
A known graphics conflict stops the launch before hashing the runtime. These timings use a
six-byte artifact. Real costs depend on file sizes, storage and process count.
