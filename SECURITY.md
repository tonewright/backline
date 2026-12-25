# Security

**Status:** built, 2026-12-25. Trust requirements and limits for local deployment.

Run as the normal user. Use only a trusted launcher, private state directory, trusted import directory,
user-selected writable local installation and trusted prefix. Never expose the CLI as a remote service,
forward untrusted requests or use Backline as a privileged helper. Keep untrusted accounts out of all
selected directories. The owner controls the process environment and must validate the executable it calls.

Backline verifies signed index bytes with ring's Ed25519 verifier before parsing. It checks sequence, expiry,
known overlapping contract versions, withdrawal, duplicate selected assets, optional machine and payload
hashes. The compiler has a separate source pin. No private signing keys are required. The application must
authenticate its own downloads and honor runtime terms. Offline installations cannot learn new withdrawals.

The local state and backup store are trusted user data. Protect them as carefully as the game directory.
Do not accept records from another account. Corruption, malicious same-user changes, concurrent uncooperative
writers, remote filesystems, bind-mount aliases and hostile sandboxes are outside the trust model. A receipt
is a rollback record, never a grant of elevated privileges. Both recovery and installation can change files.

External activation assumes a cooperative launcher. Only consume verified files within the selected hold.
Never run commands supplied by a manifest. Never add, rewrite or remove files in a managed directory.
Review graphics tool declarations and runner capabilities independently. A mapped guest path may be
unavailable inside a container. Activation v1 authorizes dispatch and cannot attest to a loaded module.

Observation uses process basenames in Prelude's visible scope. On Linux this covers processes of the current
user in the visible namespace. Unknown activity blocks access. Ensure game processes are visible before
enabling writes. File checks narrow races with unrelated launchers but cannot prevent a game starting between
checks. All participating tools must share one store and stop other writers. The product must keep its own
readers away during a pending or active start. Avoid logging tokens, absolute paths and profile data.

The profile editor can encounter private keys. Keep the profile directory private. Replacements use
a new file with mode 0600 on Unix and the directory's default ACL on Windows. The editor returns
no surrounding settings. Avoid sharing the profile or temporary files in diagnostics. An add-on's
name, marker or digest cannot prove it is trustworthy. Confirm the specific installed tool with its
owner. Never enroll an unknown DLL just to resolve an installation conflict.

Report suspected vulnerabilities privately through the host's private reporting channel if available.
Otherwise request a private contact before sharing details. Supply a revision, platform and minimal synthetic
reproduction with no game data, personal paths or credentials.
