# Steam Sort Fix · 0.1.1

[User guide](USER_GUIDE.md) · [Release notes](RELEASE_NOTES_0.1.1.md) · [Architecture](ARCHITECTURE.md) · [Validation](VALIDATION.md) · [Roadmap](ROADMAP.md) · [Changelog](CHANGELOG.md)

[Русская версия](README.ru.md)

Unofficial desktop utility for the local Steam library. It sets a custom sort title in Steam's local namespace 3 for cached games, demos, apps, music and tools. For example, **The Long Road** sorts under **Long Road** and retains its displayed title. Existing nonempty sort titles are protected. No Steam credentials or network access are required.

Library scanning and the sort preview have been tested on Windows with a real Steam library. This experimental build uses undocumented formats. Steam can sync, reject or overwrite edits. The cache may omit owned apps and include old ones. Review the entire selection before writing.

## Build and try a disposable library on Linux

Use stable Rust, Cargo, a C linker, pkg-config, libfontconfig-dev and an X11 or XWayland session. Python 3 is used only by the test suite and sample generator.

```sh
cargo build --release --locked
python3 tests/fixtures.py target/sample 42 16
target/release/steam-sort-fix
```

Enter the absolute path of target/sample, click **Find accounts**, choose 101 and scan. The sample includes a second independent account, 202. Generate a fresh sample in a new directory for each run. Click a heading to sort. Use Edit → Language to save a language preference. Hide skipped removes protected and unchecked ordinary rows while keeping review items visible. Edit → Reset filters restores the full list. Select **An**, **Die** and **Den** entries individually when the first word is an article. Bulk actions affect filtered results. Applying includes all selected rows, even hidden ones.

Exit Steam and Steam WebHelper before applying. A verified backup is created beside cloudstorage before the final prompt and retained on cancellation. Each JSON file is replaced atomically and read back. The three replacements cannot be one filesystem transaction. Power loss or a forced stop may require recovery. Never start Steam during writing.

## Command line

```sh
target/release/steam-sort-fix scan target/sample 101
target/release/steam-sort-fix apply target/sample 101 --confirm=6 --exclude=4
target/release/steam-sort-fix restore target/sample 101 target/sample/userdata/101/config/sort-backup-NUMBER
```

Use the printed backup directory in place of the example. Apply selects all eligible unambiguous rows except explicit exclusions. Repeat flags for more IDs. Both writes and restores require typing APPLY. Restore replaces the three complete snapshots for that account, **including any later edits**. It saves the current files first. If automatic rollback fails, keep Steam closed and recover all three originals from the backup.

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
```

Run tests with Steam closed. For optional parity checks set V3_REFERENCE to the path of a trusted local v3 Python script. The tests execute its parser and planner only on generated data. Use --no-default-features for a CLI-only build.

Original project code uses MIT. See [dependencies](THIRD_PARTY.md). Steam is a trademark of Valve. This project is independent of Valve.

## Desktop builds

The manual [Build desktop packages](.github/workflows/build-desktop.yml) workflow targets Windows, Linux and macOS on x64 and ARM64. Select a branch in Actions, optionally specify a trusted tag or commit, and run the workflow. Each job uses the selected source tree's own packaging script. Use a revision containing these files.

Verified packages are kept as Actions artifacts for 14 days. The workflow has read-only repository access and does not create releases. Windows uses MSVC, Linux uses GNU, and macOS uses an ad-hoc signed app bundle. For native local packaging see [validation](VALIDATION.md).

[Sort specification](SORTING_SPEC.md) · [File formats](STORAGE_FORMAT.md) · [Third-party notices](THIRD_PARTY_NOTICES.txt)
