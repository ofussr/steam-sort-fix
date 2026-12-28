# Architecture

Steam Sort Fix shares a Rust library between a Slint window and a console frontend.
The library owns the original bytes and the list of proposed changes.

| Component | Responsibility |
| --- | --- |
| `src/main.rs`, `src/console.rs` | Dispatch GUI or console requests. The Windows GUI and console use separate subsystems. |
| `ui/main.slint`, `src/gui.rs` | Menus, localization, filters, visible indices and explicit row selection. The language preference is local. |
| `src/lib.rs` | Resolve a single account, enumerate cache IDs, join records and validate selected AppIDs. |
| `src/vdf.rs` | Decode bounded slices of the binary metadata and extract common fields. |
| `src/storage.rs` | Validate namespace 3, stage a verified backup, write and verify replacements, attempt rollback. |
| `src/platform.rs`, `src/platform/windows.rs` | Installation discovery, process checks and local writer exclusion. |
| `tests/fixtures.py` | Produce disposable datasets without copying Steam data. |
| `tools/package_desktop.py` | Assemble and verify a native distribution. |

## From scan to commit

1. A worker reads the cache and three cloud files. A scan retains immutable rows and a byte snapshot.
2. The GUI holds selected IDs separately from visible row positions. Filters and column order leave the selection intact. Mass selection excludes ambiguous and protected titles.
3. The library rejects unknown IDs, protected titles and missing confirmations. It computes replacements in memory and verifies the backup before asking for final confirmation.
4. A writer guard serializes participating processes. The program checks Steam, the backup and current bytes again. Each replacement is verified. [Storage format](STORAGE_FORMAT.md) describes recovery boundaries.

The window receives worker results on its event loop. Slint virtualizes the visible list. Filtering and sorting still run on the UI thread. The core has no HTTP client, Steam login, game launch or telemetry path.

## Platform boundaries

Linux checks process names in procfs. Windows reads the registry and enumerates processes with Tool Help. macOS searches the user Application Support directory and reads command names from the system process list. All three support a manually entered Steam directory. The scan is read-only. Process checks guard writes and restores.
