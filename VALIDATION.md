# Validation

## Manual check on Windows

A user tested Steam Sort Fix on a real Steam library under Windows. The scan matched all cached IDs to metadata. The preview showed proposed sort titles and flagged existing custom titles as skipped. This check covered scanning and preview. Steam Cloud synchronization remains unconfirmed.

## Local evidence for the 0.1.1 source tree

The Debian 13 x86-64 release test run passed nine Rust tests. These exercise generated records and simulated process names. No Steam account is needed.

| Check | Coverage |
| --- | --- |
| Prefix handling and parity fixtures | All 15 articles, case, spacing, empty results, five supported categories, unsupported DLC, appinfo 39–42 |
| Writer isolation | Allow two different directories, reject a second writer to the same directory, then allow it after release |
| Account isolation | Apply to 101, preserve 202, retain collections and unknown fields, skip existing titles on rescan |
| Recovery | Byte comparison, stale previews, missing or malformed input, failed second replacement and backup restore |
| Scale | Generated cache with 20,000 IDs |
| Process detection | Linux process-name simulation, macOS command-name parsing on Linux |
| Frontend | Linux demo, filtering and saved language. Windows x64 GNU cross-build and Clippy. |

A previous comparison with the external v3 reference passed on the four synthetic formats. The current run used the built-in assertions only. To repeat the optional comparison set V3_REFERENCE to a trusted local Python file. Never put the original personal script in a public fixture directory.

## Reproduce locally

Use stable Rust with rustfmt and Clippy, Python 3.12+ and the native desktop build dependencies. Close Steam during tests. Run from the source root.

```sh
cargo fmt --all -- --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
python3 tools/package_desktop.py
```

On Windows use python instead of python3 for packaging. The script builds the local native target, copies only distribution files, generates SampleSteam, then unpacks and checks the archive. It checks binary architecture, version and the two read-only previews. Windows includes a separate CLI. macOS also verifies the ad-hoc signature.

## Local packaging checks

The workflow passed actionlint. Cargo resolved the locked dependencies for all six target triples. The Linux x64 packager built an archive, compared all extracted files, checked the ELF machine field and version, and scanned the two synthetic accounts. These local checks do not run a hosted job.

## Outstanding checks

In the [initial desktop build](https://github.com/ofussr/steam-sort-fix/actions/runs/52337021360), Linux x64, Linux ARM64 and Windows x64 passed. The macOS jobs were cancelled. Windows ARM64 stopped during parallel tests before packaging. The directory-scoped lock requires a fresh native Windows run. Passing a console check does not establish GUI behavior or Steam synchronization. For each platform record OS version, CPU, launch, menu state, scan counts, process guard, write verification and restoration against the sample. See [the guide](USER_GUIDE.md).
