# Working on Backline

**Status:** built, 2026-12-25. Repository guide for contributors and agents.

Read the [index](DECISIONS.md), [security guide](SECURITY.md) and [contribution guide](CONTRIBUTING.md).

- Backline manages deployment, receipts and launch coordination. Prelude handles paths,
  process observation and startup. The product owns selection, preferences, downloads and consent.
  Keep vendor integrations and game binaries optional.
- Keep one implementation per task. Hand-format Rust files and limit each to 500 lines.
  Document public behavior briefly. Forbid unsafe first-party Rust and preserve the Prelude pin.
- Recheck the selection and revision before changes. Preserve originals. Explain uncertainty and
  refuse unsafe changes. The library must never elevate, use the network or launch games.
- Use disposable fixtures. Never default to a user's installation. Update the index and test
  evidence when behavior changes. Separate simulated tests from live results.
- Review substantial changes independently for code, architecture and performance.
  Get owner approval before pushing or publishing.
