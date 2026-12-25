# Validation and cost

**Status:** record, 2026-12-25. Synthetic Windows x64 and Linux x64 checks.

Run `cargo bench --locked --bench plan`. The [benchmark](../benches/plan.rs) warms each operation once
and times one process against temporary files. This run used Windows x64 on NTFS and Ubuntu x64 under WSL
on the Linux ext4 filesystem. It does not measure a Linux game on a mounted Windows volume. Durations are
local observations, with no timing assertions in CI.

| Operation | Windows p50 / p95 | WSL p50 / p95 |
| --- | ---: | ---: |
| Live process snapshot, 50 trials | 21.48 / 33.28 ms | 50 / 72 µs |
| Index 500 supplied names, 100 trials | 73 / 82 µs | 26 / 29 µs |
| Open and read six bytes, 100 trials | 71 / 103 µs | 0.98 / 1.40 µs |
| Status using a shared snapshot, 100 trials | 328 / 404 µs | 4.7 / 13.4 µs |
| Current preview including process scan, 30 trials | 22.97 / 32.55 ms | 83 / 211 µs |
| Reserve current and cancel, 30 trials | 37.94 / 41.12 ms | 24.07 / 28.98 ms |
| Current preview with 1,000 adjacent files, 30 trials | 24.07 / 26.64 ms | 225 / 306 µs |
| SHA-256 of 64 MiB in memory, 30 trials | 24.97 / 26.91 ms | 26.98 / 27.61 ms |
| Detect a 64 MiB changed occupant, 30 trials | 69.02 / 83.15 ms | 32.57 / 33.24 ms |

## Why the platforms differ

The Windows current preview takes about as long as a live snapshot. Prelude's
[Windows collector](../vendor/prelude-launch/src/windows.rs) uses
[Tool Help](https://learn.microsoft.com/en-us/windows/win32/api/tlhelp32/nf-tlhelp32-createtoolhelp32snapshot)
to snapshot all processes and walk the entries. A separate local timing of snapshot creation alone had
a 20.8 ms median over 50 trials with around 657 entries. The
[Linux collector](../vendor/prelude-launch/src/linux.rs) walks visible `/proc` directories and reads command
lines only for the current UID. WSL had around 80–121 visible processes with nine for the current UID in
separate spot checks. The two environments have different work to do. A populated Linux desktop and
a Windows machine with fewer processes can produce different ratios.

Opening a small file also costs much more here on Windows. The separate Prelude survey on the same hosts
averaged 108.4 ms versus 5.77 ms over 256 installed folders. Supplying the Steam ID reduced this to 1.02 ms
and 41 µs respectively. This experiment cannot attribute the difference to any particular filesystem
filter, antivirus product or compiler setting. Hashing the same bytes in memory cost about the same.
A reservation also flushes persistent state, which costs time even when the process list is short.

Reuse one `Snapshot` per refresh and `observe_with_snapshot` when tracking a session. Keep survey and
file inspection out of the paint path. Never reuse a presentation snapshot to authorize a write. The
benchmark excludes CLI process startup, real release parsing and real DLL sizes. The last row hashes a
changed file and refuses a plan. It does not measure a successful large upgrade.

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
