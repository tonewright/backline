# Validation and cost

**Status:** record, 2026-12-25. Synthetic Windows x64 and Linux x64 checks.

The public [benchmark](../benches/plan.rs) builds a fresh example installation, warms each action once
and times one process. Run `cargo bench --locked --bench plan`. These are local release-build measurements
with Windows and Ubuntu under WSL on one machine. They are useful for regression comparisons on the same
host. WSL and Windows see different processes and storage.

| Operation | Windows p50 / p95 | WSL p50 / p95 |
| --- | ---: | ---: |
| Status using a shared snapshot, 100 trials | 402 / 806 µs | 10 / 19 µs |
| Current preview including process scan, 30 trials | 31.6 / 35.0 ms | 0.20 / 0.47 ms |
| Reserve current and cancel, 30 trials | 49.7 / 52.7 ms | 13.7 / 23.5 ms |
| Detect a 64 MiB changed occupant, 30 trials | 94.7 / 112.4 ms | 45.6 / 52.0 ms |

Status reads the receipt and hold outside the game. Cache presentation data between refreshes. The tiny
example layout excludes release parsing and real DLL sizes. The last row hashes a changed file and refuses
a plan. It does not measure a successful large upgrade. No tests assert wall time.

## Automated coverage

- Windows and Linux integration tests use public APIs for install, current update, changed update, repair,
  remove, export, content drift, changed approvals, held starts, alias and hard link rejection.
- Linux also uses a synthetic prefix with real drive links and checks the guest paths. CI requires a native
  Linux temporary directory supporting symlinks, executable files and colon names.
- Unit tests cover the two placement recipes, detached signature rejection, incompatible releases,
  restoration order, lock contention, partial writes and explicit replay of interrupted journals.
- The [independent client](../examples/external.py) runs a local stand-in, using one CLI process per transition.
  The Windows example uses the system ping utility on loopback. Linux uses sleep.

## Before product integration

1. Compare both layouts against approved real release metadata and customer-free installations. Include
   compiler updates, legacy chains, manual copies, optional modules, library selection and declined changes.
2. Run on native Linux with Steam and UMU. Verify the selected Windows profile, actual game runtime version,
   settings, log location, shader use and a full launch, update and removal cycle.
3. Exercise interruption at every write and recovery boundary on supported local filesystems. Include a
   full disk, read-only folder, title patch, concurrent launcher, sandbox and inaccessible game processes.
4. Integrate the same hold into every application reader. Keep privileged placement in its separately
   reviewed helper. Never grant a normal deployment process administrator rights.
5. Keep prefix-only disabled until a real game test proves zero game writes, including temporary files,
   configuration, runtime side effects and failure paths. Test each layout and runner capability separately.
