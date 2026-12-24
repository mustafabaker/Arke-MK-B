# MK-B Status

**Base release:** `v0.28.1`. No new release is published from this development line.

## Verified

| What | How | Result |
|---|---|---|
| Formatting | `cargo fmt --all --check` | pass |
| Behavior tests | `cargo test -p arke-mkb` | 127 pass |
| Linux app build | `ARKE_UNPORTED=1 cargo check --release --target x86_64-unknown-linux-gnu -p arke-app --bin arke` | pass |
| Windows app build | `cargo xwin check --release --target x86_64-pc-windows-msvc -p arke-app --bin arke` | pass |
| UI strings | `grep -cP '[\x{0600}-\x{06FF}]'` on the three panel files | 0 (all in `crates/app/locales/workspace.yml`) |

## Not verified

- **Windows UI clicks and drags** after `0.28.1`: only compiled here, not run on a Windows desktop.
- **Clippy gate**: `cargo clippy -p arke-mkb --all-targets -- -D warnings` fails on 18 pre-existing workspace lints.
- **i18n catalog checker**: `cargo xtask i18n check` reports 2 pre-existing problems in `README.md` and `.typos.toml`.

## Before any new release

1. Run `cargo fmt --all --check`.
2. Run `cargo test -p arke-mkb`.
3. Run both `cargo check` commands above.
4. Ask Mustafa to test the Windows UI, then bump `mkb-version.txt` once.

## Rules for new code

- Put pure logic in `crates/mkb` with unit tests. It runs in CI on Linux and Windows.
- Put UI text in `crates/app/locales/workspace.yml` (`en` and `ar`, `%{name}` for values).
- Never publish unsigned exes. Only `.github/workflows/mkb-release.yml` signs releases.
- Never delete an older release.
