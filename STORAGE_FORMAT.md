# Local cache, cloud metadata and recovery

This describes the assumptions of Steam Sort Fix 0.1.1. Valve may change the underlying formats. The application never writes appinfo or librarycache.

## Inputs

Prefer sorted `appcache/appinfo/appinfo_*.vdf` shards when present. Otherwise use `appcache/appinfo.vdf`. Read little-endian fields and the common name and type from binary KeyValues.

| Version | Layout used here |
| --- | --- |
| 39 | Inline keys and a 40-byte entry header |
| 40 | Inline keys and a 60-byte entry header |
| 41 | Shared key table addressed by the offset at byte 8 and 60-byte entry headers |
| 42 | Shard index, string table and data region with 20-byte record prefixes |

Unsupported versions, invalid bounds, missing terminators and unsupported field types encountered during parsing stop the scan.

## Writable files

All three paths below are relative to `userdata/<account>/config/cloudstorage/`.

| File | Update |
| --- | --- |
| `cloud-storage-namespace-3.json` | For each selected string AppID, decode the nested JSON string in the entry's value, set sa, re-encode it, and update the timestamp and version. Create an entry when needed. |
| `cloud-storage-namespace-3.modified.json` | Append each affected key once if absent. |
| `cloud-storage-namespaces.json` | Set the namespace 3 version to the final counter. |

Versions start above the maximum of the namespace and existing entry versions. Each update increments the counter once. Timestamps use Unix seconds. The writer preserves unrelated fields, including collection data. JSON formatting and BOMs may change. Backups preserve the original bytes.

## Failure model

Preparation creates a sibling `sort-backup-<nanoseconds>` directory and verifies all three copies. Cancellation keeps the backup. The final writer rejects changed inputs. It writes a temporary file beside each destination, flushes it, replaces the destination and reads it back. A reported error triggers rollback of the affected files. If rollback also fails, the error includes the backup path.

The group of three replacements is not crash-atomic. External processes do not participate in the writer guard. Keep Steam closed throughout the operation. Never combine files from different snapshots. Restore takes its own backup and replaces the entire group. Only use a trusted backup from the same account. Steam synchronization after restart may affect the result.

The UI stores a language code in SteamSortFix/language.txt under APPDATA on Windows or XDG_CONFIG_HOME (default ~/.config) on Unix. No account ID is stored there.
