# Security

## Protect the installation

Run Backline as the normal user. Use a trusted launcher, prefix, import directory and writable
local installation. Verify the executable path and control its environment. Never elevate a
launcher to bypass a refusal, expose deployment as a remote service or forward untrusted requests.

Keep state, backups and profiles private. Never import another account's records.
Backline assumes cooperative writers and local storage. It cannot protect against malicious
same-user changes, corrupted state, remote filesystems, bind-mount aliases or hostile sandboxes.

## Verify the files

Backline verifies the signed index with ring's Ed25519 verifier before
parsing it. It checks sequence, expiry, declared contract versions and
withdrawals. For selected runtime assets it checks duplicates, size, hashes
and machine type when supplied. The compiler has a separate pin. Clients
need no private signing keys. Preserve the [accepted catalog](docs/CATALOG.md#read-the-accepted-catalog)
even when release selection fails.

Your application must authenticate downloads and respect distribution terms. Offline clients
cannot learn of new withdrawals. Confirm add-ons with their owners. Names, markers and hashes
alone cannot establish trust. Never adopt an unknown DLL to clear a conflict.

[Development operations](docs/HOST-BUILDS.md) trust the native host to control
the authority reader. Never accept a reader or enrollment from manager input.
The fixture feature embeds public test data only. Require a separately enrolled
producer and explicit host approval. Use an independently protected key,
builder and checkout identity. A host that cannot verify current trust and
control the source and build environment must disable this path. Scope
authorized handles to a single operation under the host lock. A cached DLL,
an ID and an old receipt cannot establish current authorization.

## Coordinate starts and writes

All participating applications must share one store. Stop competing writers and
keep deployment file readers out during pending or active starts. Recovery can
change files too. For [registration status during Play](docs/INTEGRATION.md#read-registration-status-during-play),
use `registration_status`. It grants no permission to read deployment files.

Use `Deployment::open_user()` for guarded discovery and deployment of both games. Check the effective user and environment of each process.
Remove legacy placement paths from the host. A receipt cannot exclude other
programs. Preserve unrecognized records, pending journals and original backups.

Prelude sees executable names in the caller's process namespace. Linux scans cover the current
user. Verify visibility before enabling writes. Unknown activity blocks access, but an independent
launcher could still start a game between checks.

For [external activation](docs/ACTIVATION.md), verify tool declarations, runner capabilities
and sandbox visibility. Use verified files only during the approved launch. Never modify a shared
runtime or execute commands from its manifest.

## Keep diagnostics private

Profiles may contain private keys. Replacement files use mode `0600` on Unix and inherit the
directory's default ACL on Windows. Exclude profiles, temporary files, tokens and personal paths
from logs and reports.

## Report a vulnerability

Use **Security → Report a vulnerability** on GitHub. If unavailable, ask the maintainer for
a private contact without posting details in an issue. Include the revision, platform and
a minimal example without game data or credentials in the private report.

See [Tonewright’s reporting instructions](https://github.com/tonewright/.github/blob/main/SECURITY.md) for private contact options.
