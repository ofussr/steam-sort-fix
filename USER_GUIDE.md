# Steam Sort Fix user guide

[Инструкция на русском](README.ru.md) · [Sorting rules](SORTING_SPEC.md) · [Recovery details](STORAGE_FORMAT.md)

## Choose a package

Choose the operating system and CPU of the computer running the utility. Extract the full archive to a writable directory. The application has no Python runtime requirement. Builds are experimental and have no publisher certificate. A macOS ad-hoc signature has no verified developer identity.

| System | Launch | Try the synthetic library |
| --- | --- | --- |
| Windows | SteamSortFix.exe | Demo.cmd |
| Linux with X11 or XWayland | ./steam-sort-fix | ./steam-sort-fix --demo |
| macOS | Steam Sort Fix.app | "./Steam Sort Fix.app/Contents/MacOS/steam-sort-fix" --demo |

Keep SampleSteam beside the executable or macOS app. For an initial check, use account 101. Click **Scan library**. Expect 16 matched records and 13 table rows. Of those, eight are selected, four require review and one has a protected key. Account 202 provides an independent baseline.

## Review a real library

1. Launch without demo mode. Choose **Edit → Language** for English or Russian. If automatic discovery misses Steam, enter the directory containing both appcache and userdata. Click **Find accounts** and select the intended numeric ID.
2. Scan before writing. Check the account, cache count and a few known titles. The display title remains unchanged.
3. Search by title or ID, choose a category or sort by a column. **Hide skipped** leaves review rows visible. **Select visible** never confirms an ambiguous word. **Edit → Reset filters** reveals the whole list.
4. Check every selected row, including those hidden by filters. For a first write, clear the full selection before choosing one disposable demo entry. Exit Steam and its helpers.
5. Press **Apply selected**. Record the verified backup path and confirm only if the account and total are correct. Wait for completion before starting Steam again.

## Console and restore

Use `SteamSortFix-CLI.exe` on Windows, `./steam-sort-fix` on Linux, or the executable inside Contents/MacOS on macOS. The following examples use Linux paths from the package folder.

```sh
./steam-sort-fix scan ./SampleSteam 101
./steam-sort-fix apply ./SampleSteam 101 --confirm=6 --exclude=4
./steam-sort-fix restore ./SampleSteam 101 ./SampleSteam/userdata/101/config/sort-backup-NUMBER
```

**Apply includes all eligible ordinary titles except excluded IDs.** Replace NUMBER with the actual backup suffix. Both write commands require typing APPLY. Restore replaces all three files, including changes to collections made after that snapshot. Before restoring, save an independent copy of the current files and close Steam.

If files have changed, scan again. For an unknown format, stop and report the version and error with personal data removed. If rollback fails or files are missing, leave Steam closed and recover the three originals from one verified snapshot before trying again.
