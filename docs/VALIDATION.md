# Test results and benchmarks

## Verify Standalone deployment

Backline passed 120 tests on Windows and 124 on Linux under WSL, including
eight doctests per platform. Both runs passed Clippy, rustdoc, both Rust
examples and nine catalog checks. The tests use temporary
directories, a test signer and inert files. Live games and production
release files require separate verification.

Run the full suite with `cargo test --locked` or the signed fixture
tests (53 on Windows and 52 on Linux) with `cargo test --locked --lib one_way`. Add `--offline` when
dependencies are cached. See [contributing](../CONTRIBUTING.md) for
the remaining checks.

| Coverage | Fixtures |
| --- | --- |
| Both games, Install and Ensure, updates, tools and stale approvals | [Standalone](../tests/fixtures/one_way.rs) |
| Joint review, parked tools, borrowed dependencies, original restoration and last removal | [Previews](../tests/fixtures/standalone_preview.rs) |
| Durable journal boundaries, invalid records, unsupported transfers and plain receipts | [Interruption](../tests/fixtures/interruption.rs) |
| Quarantine, replacement and reactivation | [Replacement](../tests/fixtures/replacement.rs) |
| Registry exclusion across processes, aliases and shared store enforcement | [Registration](../tests/fixtures/registration.rs) |
| Guarded discovery, managed activation, cancellation and recovery | [Lifecycle](../tests/lifecycle.rs) |
| One-shot dispatch and client observation | [Launch sessions](../tests/handoff.rs) |

## Verify current Play and the signed runtime boundary

Run `cargo test --locked --offline --lib one_way::external::host_play`.
The [host fixtures](../tests/fixtures/host_play.rs) reject a development label
and substituted bytes for both games, check the unchanged catalog floor and
receipt generation, then update and remove a signed release. On Windows the
ZZZ test drops the bound request before start, reopens the store without the
client file and simulates client sightings and scan failure. The [host guide](HOST-BUILDS.md)
covers the corresponding launch and restart calls.

Run `cargo test --locked --offline --lib registration_status` to exercise
read-only samples before and during holds on both games. Simulated running
and failed scans leave the dispatch untouched. The interruption, replacement
and attached prefix fixtures also check refusal during recovery, quarantine
and mapping changes.

## Verify the producer exchange

Run `cargo test --locked --offline --features development-fixtures --test development_exchange`.
The [standalone consumer](../tests/development_exchange.rs) needs no sibling
checkout. It verifies two generations for each game, the shared inert outputs,
the exact ID, current selection, invalidated enrollment, changed payload and
staging refusals for missing, stale or revoked authority and a private
store outside the shared user location. The feature adds test data only.

The [vectors](../tests/fixtures/development-v1.json) use Overtone's inert
`runtime-producer.test.ts` fixture parameterized for each game. A disposable
copy of its `inspectRuntime` reader also verified all four builds and refused
stale IDs, checkout changes and altered bytes. The local `runtime-producer.ts`
source used for that check had SHA-256
`972f447d59a585a57b3f5282415aae503ab87aa2ffff2373e91c77034d8261c0`.
A disposable export of Stagehand `20ff80e` passed its read-only exchange
and four registration tests on Windows with the local Backline dependency.
A separate temporary Git fixture exercised Overtone's `writer.ts` source
reader with the fixture commit as its ancestry floor. Two edits at the same
dirty revision produced different digests. A non-ignored untracked file
and a deletion changed the digest. An ignored untracked file did not.
No production builder, enrollment storage or game installation participated.

## Verify development runtimes

Run `cargo test --locked --offline --lib one_way::external::development`.
The [development fixtures](../tests/fixtures/development.rs) use a separate
disposable producer. They cover independent enrollment, revocation, signatures, contract
and output checks, the compiler pin, cache damage, both games, identity-only
switches after a lost reply, explicit return, catalog conflicts, interrupted
changes and restoration on both games. The [interruption tests](../tests/fixtures/interruption.rs)
check the saved origins and rollback of earlier signed journals.
Run `cargo test --locked --offline --lib plain_store_recovers` to interrupt
a development switch, discard the handles and producer files, then inspect
and recover from a plain store. Both games exercise interrupted signed return
and last removal with original restoration.
Direct Play stops before starting a process. Windows WuWa also exercises manual
Play without contacting a launcher. Host enrollment and production builds
require independent verification.

## Verify routine manual Play

Run `cargo test --locked --offline --lib one_way::external`. The
[route checks](../tests/fixtures/external.rs) cover platform, graphics and
tier restrictions. The Windows [manual Play tests](../tests/fixtures/current_play.rs)
exercise options, single-use consent binding, signed evidence, file drift,
missing backups, delayed client evidence and lost replies. The snapshots are
simulated. No renderer or gameplay result is inferred.

## Reconcile a catalog with Stagehand

Run `cargo test --locked --offline --lib accepted_catalog` in Backline for the
[store tests](../tests/fixtures/accepted_catalog.rs). Run
`python tools/check_catalog.py ../stagehand` for the same tests and an
[exchange with Stagehand](../tests/fixtures/catalog_exchange.rs). Use `python3`
on Linux. The script reads two files from the local Stagehand commit
`26a6eece32bb6e26faee344fe3fc90d8854b786b` and builds a disposable Backline
test copy offline. The same index crate is in Stagehand `60ab264`,
which integrates Backline `28035ef`. This check builds the index reader only.
The check needs cached dependencies. No helper, downloads, game
files, external signing keys or Stagehand worktree changes are needed.

The nine tests cover absent and malformed state, contention, signed byte and
signature changes, wrong sequence and digest, missing objects, expiry, refusal,
withdrawal, equal-sequence conflict, stale staging and verification of the same
artifacts by both readers. The consumer verifier uses its fixture entry point.
The product updater, platform trust and live installation remain untested here.

## Check a signed release

Use Stagehand’s signed integration fixture with an authorized detached import.
Keep production material out of this checkout. Backline’s standard suite uses
a test signer and never loads runtime binaries.

## Measure local costs

Use `cargo bench --locked --offline --bench plan`. In the same optimized
build, each path reviewed a changed 64 MiB file in a temporary game-local
example. Each ran once to warm up, then 30 times. Both paths reported drift
and a blocked repair. Joint review shares a file scan between inspection
and planning. Apply still revalidates the approved revision independently.

| Host | `plan` then `inspect` p50 / p95 | `review` p50 / p95 |
| --- | ---: | ---: |
| Windows x64 | 102.1 / 109.4 ms | 52.0 / 65.6 ms |
| Ubuntu x64 under WSL | 67.1 / 92.8 ms | 33.6 / 35.1 ms |

These timings include filesystem reads and process surveys. They exclude
downloading, signed catalog parsing, game startup and rendering.

### Historical measurements

<details>
<summary>Earlier builds, discovery filters and process scans</summary>

The following measurements predate the Standalone-only change.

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
It excludes real release parsing and actual DLLs. The 64 MiB file test measures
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

Before the [Prelude collector update](https://github.com/tonewright/prelude/blob/418ceeac7d545e23ff9c85df0093d6e5827342af/docs/COST.md),
Windows medians were 25.92 ms for a snapshot, 27.41 ms for preview and 42.48 ms for reservation
and cancellation.
Locks and receipts also changed. Use Prelude's paired test to isolate the collector.

Reuse the snapshot from `observe_session` or `observe_with_snapshot` for status displays.
Keep file inspection off the UI thread. Always take a fresh observation before writing.

</details>

## Managed placement comparison

<details>
<summary>Historical comparison with the first managed implementation</summary>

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

</details>
