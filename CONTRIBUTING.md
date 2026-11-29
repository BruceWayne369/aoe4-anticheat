# Contributing

Thanks for helping keep AoE4 fair.

## Ground rules (PRs that break these are closed)

- **No game interaction.** No memory reading/writing, DLL injection, hooking, driver code, or traffic to Relic/Microsoft servers.
- **No player names or IDs** hard-coded, published or uploaded as "cheaters".
- **Every detection signal explains itself** in plain language and has a test.
- **Keep dependencies minimal.** Each new crate is more code we have to trust. Explain any new dependency in the PR.

## How to contribute

1. Fork, create a branch, make your change.
2. Run before pushing:
   ```bash
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test --all
   ```
3. Open a pull request and fill in the checklist.

All changes are reviewed by the maintainer before merging. Nobody pushes directly to `main`.

## Good first contributions

- Tune thresholds in `crates/core/src/risk.rs` with data showing fewer false positives
- New signals using public data only
- Translations of the README
- Testing on different Windows setups

## Releases

Release binaries are built only by GitHub Actions from reviewed code on `main`. Never trust an `.exe` posted anywhere else, including in issues or PRs.
