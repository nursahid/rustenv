---
trigger: always_on
---

# Release Changelog & What's New Rule

Every time the RustEnv application version is incremented or a new feature/release update is built and pushed to GitHub:

1. Always update the `## What's New?` section near the top of `README.md` with a concise bulleted list of the new features, improvements, and bug fixes for that version (newest version first).
2. Keep the version number in `README.md` (`What's New?`), `Cargo.toml`, `RustEnv.iss`, `scripts/build-release.ps1`, and the status bar in `src/app/mod.rs` synchronized.
