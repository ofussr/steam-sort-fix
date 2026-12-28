# Sorting rules

## Eligibility

Read numeric subdirectory names and numeric filename prefixes followed by an underscore in `appcache/librarycache`. Intersect this set with appinfo records. The cache can contain obsolete IDs and omit owned titles.

Only `game`, `demo`, `application`, `music` and `tool` are eligible. Skip DLC and all other types. Only titles with a recognized prefix produce rows. An existing nonempty `sa` is protected, including values created by an earlier run.

## Prefix and selection

Match the first word at the start, ignoring case. Require whitespace and at least one remaining non-whitespace character. Remove just that word and its following whitespace. Preserve the remaining spelling and punctuation.

| Language | Words |
| --- | --- |
| English | A, An, The |
| German | Der, Die, Das, Den, Dem, Des, Ein, Eine, Einen, Einem, Eines, Einer |

| Display title | Proposed key | Initial decision |
| --- | --- | --- |
| The The End | The End | Selected |
| Die Young | Young | Review individually, usually keep |
| Die Siedler | Siedler | Review individually |
| An Adventure | Adventure | Review individually |
| Den of Wolves | of Wolves | Review individually, usually keep |
| The | — | No row |
| Theory | — | No row |

An, Die and Den always require an individual decision. A skipped review is left untouched. The GUI keeps review rows visible when **Hide skipped** is active. That filter hides protected rows and ordinary unchecked rows. Search, category and skip filters intersect. Resetting filters never changes selected IDs.

The console selects ordinary eligible rows by default. Each `--confirm=ID` opts in one ambiguous row, while `--exclude=ID` takes precedence. Both flags are repeatable. Only the sort key changes inside the title metadata. See [storage details](STORAGE_FORMAT.md).
