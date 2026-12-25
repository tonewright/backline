# Working on Backline

**Status:** built, 2026-12-25. Guide for changes to this repository.

Read [the index](DECISIONS.md), [trust boundary](SECURITY.md) and [contribution guide](CONTRIBUTING.md).
Keep one responsible implementation per subject and hand-format files. Stay under 501 lines per Rust file.
Document public behavior briefly. Keep unsafe code forbidden in first-party Rust and preserve the vendor pin.

- Backline owns deployment, receipts and handoff coordination. Prelude owns paths, observation and launch.
  The product owns selection, preferences, downloads and user consent. Keep vendors and game binaries optional.
- Bind every change to a fresh validated selection and revision. Preserve originals, call out uncertainty
  and refuse unsafe changes. No privilege prompts, network requests or game launches in the library.
- Use disposable fixtures. Update the [decision index](DECISIONS.md) and evidence with behavior changes.
  Report synthetic and live verification separately. Never test against a user's installation by default.
- Review substantial changes independently for code, architecture and performance. Publish or push only
  with the owner's explicit approval.
