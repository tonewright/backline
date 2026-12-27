# Local builds and current Play

## What the host can use today

WuWa and ZZZ support Backline-owned Standalone placement from a signed release.
A local directory can supply the catalog, detached signature and payloads.
Backline verifies the signed selection, lengths, digests and compiler pin.
[Review and stage](CATALOG.md) that release through the shared store. Use
Install for a clean target or an approved Ensure to change a managed release.

Development runtimes require the local API below. Backline v0.1.0 and
`28035ef` only support signed releases. Stagehand's `Installed::Development`
alone carries no placement authority. Upgrade all participating hosts before
using this feature. Older readers must stop on a development receipt.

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

## Verify a development build

The native host explicitly enrolls a trusted local producer, the checkout
instance and the builder using protected evidence outside the checkout.
Keep approval, key material and output snapshots private. Retire the enrollment
when a pooled path is reused. Trusting a host executable alone says nothing
about the DLL. Never accept trust anchors from a request, worktree or manifest.

1. Under the product reference lock, load fresh `DevelopmentTrust` from that
   enrollment. It contains the raw 32-byte Ed25519 `public_key` and the independent
   `checkout` and `builder` SHA-256 pins. Reject revoked or ambiguous evidence.
2. Call `DevelopmentBuild::verify(&trust, manifest, signature)?`. Check
   `game()`, `source_digest()`, `generation()`, `profile()`, `contracts()`,
   `artifacts()` and `id()` against the exact approved output and host state.
   Enforce all product contracts and cross-host references in Stagehand.
3. Stage with `store.source(game).stage_development(&build, &directory)?`.
   Use `at_catalog(&accepted)` when reconciling an observed signed floor.
   Backline verifies the fixed outputs, including on cache hits. Supply
   `dxcompiler.dll` if the independently pinned compiler is missing from cache.
   A development import cannot create, advance or lower the signed floor.
4. For each trusted operation use `store.with_development(&build)` and reopen
   the same installation ID on that temporary handle. This grants access to
   exactly one verified build in the existing store. Keep all derived handles
   inside the host trust lock. Discard them before waiting for consent.
   Recheck enrollment, exact build ID, product state and consent on return,
   before applying and again before reserving or consuming a launch.
   Backline cannot observe revocation in a separate host registry.

### Producer format

Sign the ASCII bytes `overtone.runtime.development.v1` followed by one NUL
byte and the exact UTF-8 manifest bytes. Use a separate development key.
Pass the raw detached 64-byte Ed25519 signature. The manifest is a JSON object
of at most 16 KiB. All digests and generation IDs use 64 lowercase hex digits.

| Field | Required value |
| --- | --- |
| `format` | Integer `1` |
| `game` | `wuwa` or `zzz` |
| `machine` | `windows-x86_64` |
| `checkout` | Enrolled checkout instance digest, independent of path |
| `builder` | Approved builder digest |
| `source` | Digest of the reviewed source and build inputs, including local edits, dependencies and toolchain |
| `generation` | Unique ID of this build invocation, even for identical outputs |
| `profile` | `dev`, `fast`, `measure` or `release`. All four are development builds here. |
| `contracts` | Object mapping contract names to unsigned 32-bit numbers. Include `settings` and match all known pins. |
| `runtime` | Object with `size` in bytes and `sha256` of `overtone-d3d12-runtime.dll` |
| `schema` | Object with `size` and `sha256` of `overtone.settings.json` |

Use the same manifest bytes on every reopen. The opaque `DevelopmentId`
commits to the producer key and signed message. A different checkout,
generation or encoding changes it. Backline determines every destination.
The compiler, alternate modules, paths and trust settings cannot be added
to this manifest. See the [fixture producer](../tests/fixtures/development.rs).

## Review and checkpoint a switch

Use `install.review(intent)` under the ordinary read guard. Compare
`guard.origin()`, `status.origin()` and `local.before.origin()`. Save both
the prior origin and the expected `local.after.origin()`.
For GameLocal, `None` means no active runtime. `RuntimeOrigin::Signed(version)`
and `RuntimeOrigin::Development(id)` identify different kinds of evidence.
`release` is absent on development receipts. Keep registration, host references,
floor, exact files, ownership bits, generation and review revisions in the
checkpoint. Release the guard before applying the approved revision.

| Request | Behavior |
| --- | --- |
| `Intent::SelectDevelopment { build: build.id().clone() }` | Explicit initial placement or switch to this authorized build. An identity-only switch increments generation even when all files match. |
| `Intent::Repair` | Reconcile only the current origin. A development receipt requires the same authenticated build and verified replacement objects. Restage if necessary. |
| `Intent::ReturnToSigned { release }` | First reconcile floors and [stage an eligible signed release](CATALOG.md). Review and commit on the same registration. An ordinary signed Ensure cannot silently leave development. |
| `Intent::Remove` | Remove unchanged owned files and restore originals. Preserve borrowed files and their absence. No producer or catalog is required. |

Use the normal [recovery sequence](PLACEMENT.md#recover-a-deployment).
A pending journal must match the saved target, directory and revision.
Compare `pending.origins` with both checkpoint origins. The committed receipt
still describes `before`. An interrupted change can be undone without producer
access. Older journals may lack this pair. Keep the original checkpoint
checks for those journals and never infer an origin from a filename.

For a committed switch require the approved `last_revision`, generation
increment, exact expected origin and guarded file and ownership readback.
An identity-only switch writes the receipt atomically without a file journal.
Even if no file changed, a new generation distinguishes that commit from an
unchanged selection. A lost reply grants no retry.
The development receipt uses format 3. Signed receipts retain their previous
interpretation. Cache objects stay protected while referenced by receipts.

## Play a development build

On a fresh authorized handle, call `prepare_development(build.id())` for a
direct tokenized Windows or UMU launch. Consume with `begin_launch`. Apply the
same graphics, tier and observation rules as for signed Play. For Windows
WuWa manual Play, use `review_development_play(&options)`, bind the full
review and route to consent, then `prepare_development_play(&review)` and
`begin_external_play(&token, &fresh_options)`. Never fall back to another
route after refusal. Persist and [resume observation](#resume-observation-after-a-restart)
on the ordinary handle even if the build is no longer authorized.
