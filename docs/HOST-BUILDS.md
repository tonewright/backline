# Local builds and current Play

## What the host can use today

WuWa and ZZZ support Backline-owned Standalone placement from a signed release.
A local directory can supply the catalog, detached signature and payloads.
Backline verifies the signed selection, lengths, digests and compiler pin.
[Review and stage](CATALOG.md) that release through the shared store. Use
Install for a clean target or an approved Ensure to change a managed release.

**Only a trusted native host may authorize a development build.**
The host supplies protected enrollment and current selection under its locks.
Keep this path out of manager requests, CLI input and ordinary signed calls.
The `development-fixtures` feature only adds inert vectors. Stagehand's
`Installed::Development` alone carries no placement authority. Older readers
must stop on a development receipt.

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

1. Under the host product reference lock, use the independently selected
   checkout instance, game and profile to open the protected enrollment.
   Require one active record with the approved private home, current physical
   checkout instance, builder and Ed25519 public key. Decode the enrolled
   `public_key` hex to 32 bytes. Construct `DevelopmentTrust` with that key
   and the enrolled `checkout` and `builder` digests. Never use a bundle
   to select its own authority.
2. Hold the producer's `inventory.lock` through the operation. Read
   `current/<game>/<profile>` as exactly 64 lowercase hex characters.
   Read only that immutable `objects/<id>` beneath the enrolled home.
   Refuse links, aliases, missing evidence and uncertain publication. Never
   search for an alternative build, fall back to another generation or take
   the most recent file. Backline never discovers producer homes.
3. Call `DevelopmentBuild::verify(&trust, manifest, signature)?` on the exact
   `manifest.json` and raw `manifest.sig`. Compare `id().as_str()`, `game()`,
   `profile()`, `generation()`, `source_digest()` and `contracts()` with the
   current selection, host approval and product requirements. Call
   `verify_provenance(bytes)` on the exact `provenance.json` bytes. The host
   reviews its contents and build policy. Call `verify_output(role, bytes)`
   for both `DevelopmentRole::Runtime` and `DevelopmentRole::Schema`.
4. Implement `DevelopmentAuthority::lookup(checkout, game, profile)` in the
   trusted host. Read the protected enrollment and current pointer afresh
   under the existing locks. Return `DevelopmentEnrollment { trust, current }`
   or an error. Never use the expected ID as the lookup result. The callback
   must not acquire locks or call Backline. `build.recheck(&reader)?` compares
   all three pins and the exact current ID. `build.authorize(Arc::new(reader))?`
   also attaches the reader to a temporary verified handle. Only the host can
   detect enrollment revocation. A signature remains verifiable after revocation.
5. Reject missing, revoked or ambiguous authority, a replaced builder or key,
   an invalidated checkout, a moved current pointer and an unavailable lock.
   Revoke before returning a pooled worktree. Require new enrollment and a
   fresh generation on reuse. Discard handles before releasing either lock,
   waiting for consent or crossing a restart. Repeat the checks at review,
   staging, apply, Play reservation and consumption. A failed check blocks
   development use. Preserve matching rollback, safe removal, observation
   and explicit signed return.

### Use the portable exchange

Enable `development-fixtures` on the **test dependency**. Read
`backline_deploy::DEVELOPMENT_VECTORS` or `stagehand::backline::DEVELOPMENT_VECTORS`.
The feature embeds the [exchange file](../tests/fixtures/development-v1.json).
It adds no producer code or private keys. The [consumer test](../tests/development_exchange.rs)
uses only the public verifier. No sibling repository is required.

The outer JSON envelope is test transport. For each game, use `enrollment`
only to seed a separate simulated registry. Decode `builds[i].signature` from
lowercase hex. Pass the UTF-8 bytes of the decoded `manifest` string directly
to the verifier. Never reserialize it. The shared `inputs` strings are the
exact UTF-8 provenance, runtime and schema bytes. Both generations must
verify against them. Move `current` from the first ID to the second, then
retire the checkout. The first approval must become stale on the move.
The second must fail after retirement. `modified_runtime` changes a single
byte without changing the length. Reject it for either generation.

### Producer format

Sign the ASCII bytes `overtone.runtime.development.v1` followed by one NUL
byte and the exact UTF-8 manifest bytes. Pass the raw detached 64-byte
Ed25519 signature. Use compact `JSON.stringify` encoding, no BOM, whitespace
or trailing newline, and the field order below. Use `size` then `sha256` in
both role objects. Preserve contract insertion order. Contract names match
`[a-z][a-z0-9_-]*` and must be unique. The manifest limit is 16 KiB.
Digests and generation IDs are 64 lowercase hex digits. The ID is SHA-256
of the raw 32-byte public key followed by the complete signed message,
including its domain and NUL byte.

| Field | Required value |
| --- | --- |
| `format` | Integer `1` |
| `game` | `wuwa` or `zzz` |
| `machine` | `windows-x86_64` |
| `checkout` | Enrolled checkout instance digest, independent of path |
| `builder` | Approved builder digest |
| `source` | SHA-256 of exact `provenance.json` bytes covering the reviewed source and build inputs |
| `generation` | Unique ID of this build invocation, even for identical outputs |
| `profile` | `fast`, `measure` or `release`. All three are development builds here. |
| `contracts` | Object mapping contract names to unsigned 32-bit numbers. Include `settings` and match all known pins. |
| `runtime` | Object with `size` in bytes and `sha256` of `overtone-d3d12-runtime.dll` |
| `schema` | Object with `size` and `sha256` of `overtone.settings.json` |

Use the same manifest bytes on every reopen. The opaque `DevelopmentId`
commits to the producer key and signed message. A different checkout,
generation or encoding changes it. Backline determines every destination.
The compiler, alternate modules, paths and trust settings cannot be added
to this manifest. See the [fixture producer](../tests/fixtures/development.rs).

### What the source digest covers

The producer signs `source = SHA256(provenance.json)` over the exact bytes
it publishes. Overtone's local producer records the Git revision, dirty
flag and a tree digest. It hashes the revision and dirty flag followed by
sorted pairs of source path and file digest. It reads the working bytes of
tracked files and non-ignored untracked files. Deleted files are absent
from the snapshot. This distinguishes two edits even if both have the same
commit and dirty flag. Ignored untracked files are outside the snapshot.

The producer also records the Cargo.lock digest, Rust compiler identification,
native library pins, Forte version, build arguments, game, checkout and builder.
It compares the snapshot with the reviewed source before building and checks
the worktree again before signing. Overtone must verify the physical checkout,
producer and build environment separately. Backline checks the digest and
output bytes. It cannot establish that the producer declared every input.
The portable test vectors use synthetic revision, dirty and tree values only.

## Review and checkpoint a switch

After verifying the selected evidence, attach fresh authority with
`let authorized = build.authorize(reader)?`. Pass that handle to
`store.source(game).stage_development(&authorized, &directory)?`.
Both producer outputs must be present even on cache hits. Supply the
independently pinned compiler separately if absent from the cache.
Development never updates the signed catalog. A supplied `at_catalog`
observation must still match.

For each review and apply, renew authority and reopen the same registration
with `store.with_development(&authorized).target(&id)?`. Keep the product
reference and producer inventory locks throughout each operation. Backline
calls the reader during planning, after progress callbacks before each write
and before committing the receipt. Loss of authority stops the change and
uses the normal rollback path. The reader must never reenter Backline.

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

### Reopen without development authority

Open the ordinary store and call `store.target(&saved_id)?`. While idle,
`inspect()` reports the observed slots, which may be partially written.
`status(&snapshot)` reports the committed origin and generation. With
`recovery_required` set, use `pending_deployment()` and compare the saved
checkpoint as above. The ordinary `read_guard()` and new deployment reviews
require a settled record. Under host exclusion, call
`recover_revision(&approved_revision)` to undo a matching interruption.
Recheck the settled registration, status and files under a fresh guard.

A fresh review of `ReturnToSigned` or `Remove` can then proceed without
a development handle or checkout. The signed release must still be eligible
and staged. Removal still requires intact originals and unchanged owned files.
Development repair and Play stay blocked. Check `Plan::changed()` for an
identity-only commit even when the file list in `Report::changed` is empty.

## Play a development build

On a freshly authorized handle, call `prepare_development(build.id())` for a
direct tokenized Windows or UMU launch. Consume with `begin_launch`. Apply the
same graphics, tier and observation rules as for signed Play. For Windows
WuWa manual Play, use `review_development_play(&options)`, bind the full
review and route to consent, then `prepare_development_play(&review)` and
`begin_external_play(&token, &fresh_options)`. Renew host authority at both
reservation and consumption. Never fall back to another
route after refusal. Persist and [resume observation](#resume-observation-after-a-restart)
on the ordinary handle even if the build is no longer authorized.
