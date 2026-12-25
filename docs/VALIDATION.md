# Validation and cost

**Status:** record, 2026-12-25. Synthetic Windows x64 and Linux x64 checks.

Run `cargo bench --locked --bench plan`. The [benchmark](../benches/plan.rs) warms each operation once
and times one process against temporary files. This run used Windows x64 on NTFS and Ubuntu x64 under WSL
on the Linux ext4 filesystem. It does not measure a Linux game on a mounted Windows volume. Durations are
local observations, with no timing assertions in CI.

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

On the same Windows host before the Prelude update, the median snapshot took 25.92 ms,
a current preview took 27.41 ms and reserving then cancelling took 42.48 ms. The new
[Prelude collector](../vendor/prelude-launch/docs/COST.md) tries basic process information first and
retains Tool Help for fallback. The paired collector test is the better way to isolate that change.
The end-to-end runs also include changes to locks and receipts. Different process populations and
background workloads affect comparisons across runs.

Small file reads still cost more on this Windows host. A reservation flushes persistent state.
In-memory hashing was comparable. These measurements do not identify a particular antivirus,
filesystem filter or compiler setting as the cause.

Reuse the `Snapshot` returned by `observe_session` for a local launch or `observe_with_snapshot` for
an external one. Keep survey and
file inspection out of the paint path. Never reuse a presentation snapshot to authorize a write. The
benchmark excludes CLI process startup, real release parsing and real DLL sizes. The last row hashes a
changed file and refuses a plan. It does not measure a successful large upgrade.

## Managed placement comparison

We also alternated binaries built from `7eb3f5e` and the managed implementation on each host.
The table reports the median of three run medians per binary, with the same warmup and trial counts
as above. Use the paired columns for comparisons. Other builds were active during this run.

| Operation | Windows before / after | WSL before / after |
| --- | ---: | ---: |
| Shared-snapshot status | 404 / 384 µs | 12.26 / 12.30 µs |
| Current preview | 3.17 / 3.16 ms | 185 / 168 µs |
| Reserve current and cancel | 27.91 / 20.06 ms | 31.57 / 28.91 ms |
| Managed external preview | new / 4.29 ms | new / 153 µs |
| Managed external reserve and cancel | new / 36.21 ms | new / 23.62 ms |
| Managed external reservation blocked by a proxy | new / 8.19 ms | new / 172 µs |

The original path showed no consistent slowdown in these samples. The Windows baseline for reserving
and cancelling varied from 17.97 to 38.98 ms between runs. Even the unchanged in-memory hash varied
substantially. These data cannot establish a speedup or a bound on tail latency.

Managed external activation reads a separate inventory and manifest. Each authorization boundary
verifies the selected files again. A known graphics occupant rejects a start before hashing the runtime.
The existing game-local status path performs no additional filesystem reads. The example uses a six-byte
artifact. Actual game costs depend on the files verified, storage and process population.

## Automated coverage

- Windows and Linux integration tests use public APIs for install, current update, changed update, repair,
  remove, export, content drift, changed approvals, held starts, alias and hard link rejection.
- Linux also uses a synthetic prefix with real drive links and checks the guest paths. CI requires a native
  Linux temporary directory supporting symlinks, executable files and colon names.
- Unit tests cover the two placement recipes, detached signature rejection, incompatible releases,
  restoration order, lock contention, partial writes and explicit replay of interrupted journals.
- The [combined launcher](../examples/play.rs) exercises the shared observer through the entire
  deployment lifecycle. It launches a real native stand-in on both hosts. Linux uses synthetic prefix
  mappings and a local UMU stand-in. [Handoff tests](../tests/handoff.rs) cover stale and mismatched
  IDs, wrong installations, unavailable routes, restart, and a client exiting before the first poll.
- [Managed tests](../tests/lifecycle/managed.rs) exercise shared selections, disable, rollback, interrupted
  publication, collection pins, changed files, profile substitution and competing tools. The
  [external activation example](../examples/managed.py) consumes the manifest before dispatch.
- The [independent client](../examples/external.py) runs a local stand-in, using one CLI process per transition.
  The Windows example uses the system ping utility on loopback. Linux uses sleep.

## Signed release rehearsal

[check_release.py](../tools/check_release.py) takes a native CLI, an absolute or relative directory
containing the signed index pair and all import basenames, and a version. Run the release build
from the repository root with currently accepted metadata and authorized local artifacts.

```sh
python3 tools/check_release.py target/release/overtone-deploy /path/to/import VERSION
```

On Windows use `python` and append `.exe` to the executable. The rehearsal ran on Windows and WSL
with publisher index sequence 68 and version `26.1224.0`. Both layouts passed resolution, staging,
profile configuration, hard interruption of a worker during a temporary write, repeated recovery,
repair, compiler replacement, reservation and cancellation, legacy adoption and removal. Managed
external checks verified every artifact, the manifest and prefix mapping where applicable, then
disabled and removed the selection, collected the directory and compared game files byte for byte.
WuWa also
exercised tagged configuration and synthetic active and parked add-ons. The executable placeholders
were inert. No runtime was loaded. The source checkout contains no publisher payloads.

## Before product integration

1. Extend historical coverage with additional approved releases, nested chains, companion conflicts,
   optional modules, real add-on versions and declined changes.
2. Run on native Linux with Steam and UMU. Verify the selected Windows profile, actual game runtime version,
   settings, log location, shader use and a full launch, update and removal cycle.
3. Exercise interruption at every write and recovery boundary on supported local filesystems. Include a
   full disk, read-only folder, title patch, concurrent launcher, sandbox and inaccessible game processes.
4. Integrate the same hold into every application reader. Keep privileged placement in its separately
   reviewed helper. Never grant a normal deployment process administrator rights.
5. Keep prefix-only disabled until a real game test proves zero game writes, including temporary files,
   configuration, runtime side effects and failure paths. Test each layout and runner capability separately.
