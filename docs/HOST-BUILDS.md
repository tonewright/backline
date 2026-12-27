# Local builds and current Play

## What the host can use today

WuWa and ZZZ support Backline-owned Standalone placement from a signed release.
A local directory can supply the catalog, detached signature and payloads.
Backline verifies the signed selection, lengths, digests and compiler pin.
[Review and stage](CATALOG.md) that release through the shared store. Use
Install for a clean target or an approved Ensure to change a managed release.

Neither Backline `28035ef` nor v0.1.0 authorizes a developer-built runtime.
Stagehand `d3117b7` can retain a development product in update selection.
Its runtime acquisition rejects `Installed::Development`. Trust in a host
executable does not identify the runtime DLL or its support files. A profile
build setting, version string or locally generated manifest grants no authority.

Keep development deployment and Play unavailable until both libraries agree on
the evidence below. Never copy a DLL into a managed slot, adopt an unowned file,
rewrite a receipt or mint a catalog entry for a local build. Leave conflicts
intact for review. There is no supported development-to-release transition yet.

## Start a current signed ZZZ binding on Windows

This direct Prelude route works on both revisions. Use the Prelude re-export
from the same Backline dependency. Keep the host's product and binding checks
under its existing lock, including outstanding operations and exact release.

1. Reopen the saved registration with `Deployment::open_user()?.target(&install_id)?`.
   Under `install.read_guard()?`, match `guard.registration()?` to the approved
   game, root, library, environment and placement. Build the game files with
   `game.description()?.at(&root)?`. Check the guard and drop it before reserving.
2. Use tokenized effective arguments with one explicit DX12 option, for example
   `prelude::Launch::windows(files).arg("-force-d3d12")`. Pass the same tokens to
   `install.preflight(&args)?`. Omit WuWa texture flags. Raw Windows arguments,
   implicit graphics and manual Kuro Play are unsupported for ZZZ.
3. Call `install.prepare_current(&release)?` on the settled installation.
   This checks the current release and files without applying a repair.
   [Catalog expiry and withdrawal](INTEGRATION.md) still apply. The reservation
   does not capture command arguments. Recheck the approved command in the host.
4. Save the pending attempt privately before `install.begin_launch(&hold.token, launch)?`.
   This revalidates the binding and checks the actual command. Persist
   `bound.binding().to_owned()` as the dispatch ID alongside the installation ID
   before calling `bound.start()` once. If persistence fails, stop and recover.
   Only cancel a known unused reservation with `install.cancel(&hold.token)`.
5. Poll `install.observe_session(&mut session)?` while the Prelude session lives.
   Use the returned snapshot for status. Keep a single observation history.
   Starting, Running and Unknown keep the hold. Idle releases it.

### Resume observation after a restart

Open the same store and registration, then call
`install.observe_with_snapshot(&dispatch_id)?` or `install.observe(&dispatch_id)?`.
Use the saved dispatch ID even if the client file has disappeared. Skip fresh
launch setup during recovery. The reservation token and a PID cannot resume
the session. The live client handle is lost on restart.

Backline remembers a client sighting across restarts. A successful empty scan
after that sighting clears the hold. An empty scan before it, a failed scan,
a launcher exit or a timeout cannot establish completion. Never replay a
dispatch or fall back to another start. For lost replies or a missed client,
[recover the hold](PLACEMENT.md#recover-a-launch) only after the operator has
stopped all possible launches. Read the owner's fresh `hold_revision` and use
`reconcile_cancelled`, which checks the revision and idle state again.

## Proposed development contract

This is a proposal for the host, Stagehand and Backline. It adds no API today.

| Owner | Required evidence or action |
| --- | --- |
| Overtone | Explicitly enroll the trusted builder and checkout outside writable worktrees. Produce authenticated, immutable evidence for the reviewed source snapshot, checkout instance, builder, build inputs, profile, target, game, compatible contracts, unique build generation and each artifact's role, size and SHA-256. Retire enrollment when a pooled path is reused. |
| Stagehand | Verify the enrolled producer and exact evidence under the shared inventory lock. Bind consent, product state and pending work to the build identity. Distinguish a signed release from a local build even when versions or bytes match. Recheck trust and inputs at apply and Play. |
| Backline | Accept verifiable runtime evidence through a distinct trusted source. Derive required roles, destinations and compiler constraints from trusted game descriptions. Verify bytes into immutable storage. Bind origin and evidence digest to review, receipt, journal, readback and launch authorization in the same deployment store. |

A caller-supplied digest or trust flag alone cannot authorize code placement.
No per-worktree file tables or independent writer are needed. All worktrees
share the same registration for the same installation. Switching builds,
including identical output from another checkout, requires a new review.
Ensure and Repair must never silently select a different development build.

Revalidate the exact active origin at reservation and consumption. Preserve
route, tier, original, idle and recovery checks. WuWa manual Play needs its
own reviewed evidence on this path. Never fall back after a refusal. Missing
or revoked evidence blocks development staging and Play. Keep recovery and
safe removal possible from recorded ownership without the original checkout.

Return to a signed release through an explicit reviewed change on the same
registration. Reconcile the accepted catalog floor, require a currently
eligible signed selection and stage its exact artifacts. A local build must
never advance or reset that floor. Commit the new active identity only after
verified readback. On interruption, roll back or preserve pending recovery.
Keep original backups, borrowed files and their absence, and foreign files
protected through the switch and last removal.

Before enabling this path, test both games across worktrees at the same commit,
identical output from a new build, path reuse, evidence revocation, changed
bytes after consent, stale Play, lost replies, interrupted return, withdrawal
and final restoration. The [current fixtures](../tests/fixtures/host_play.rs)
cover the signed boundary and ZZZ recovery only.
