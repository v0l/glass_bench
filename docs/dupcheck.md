# dupcheck

`dupcheck` is a small binary in this workspace that blocks a second copy of anything. It reads Rust sources only and runs in well under a second.

It reports three things:

- clones: 12 or more similar lines (strings and numbers normalised) shared by two files
- role members: a function whose name starts with a role prefix, defined outside the one file that owns that role
- shadowed exports: a top level function with the same name as a public function of a dependency we own

## Files

A repo keeps its configuration in `scripts/duplicates/`:

| File | Content |
| --- | --- |
| `sources.txt` | One source directory per line, relative to the repo root. Without it every `crates/*/src` is read. |
| `roles.txt` | A prefix, then the one file that may define functions with that prefix. |
| `baseline.txt` | The clones and role members that exist today. It may only shrink. |

`DUPCHECK_DEPS` holds a path list (like `PATH`) of dependency source folders whose public functions must not be redefined. `DUPCHECK_DIR` moves the configuration folder and `DUPCHECK_ROOT` the repo root.

## Commands

```
bash scripts/check-duplicates.sh            check, fails on anything not in the baseline
bash scripts/check-duplicates.sh --changed  check only files that differ from main
bash scripts/check-duplicates.sh --report   list the largest clones
bash scripts/check-duplicates.sh --shrink   drop baseline entries that are gone
bash scripts/check-duplicates.sh --init     write a fresh baseline
```

The check runs in CI and in the gates in `AGENTS.md`.

## Using it from another repo

Build it from this repo and run it with the other repo as the root:

```
cargo install --git https://github.com/v0l/glass_bench dupcheck
DUPCHECK_ROOT=. dupcheck check
```

Copy `scripts/check-duplicates.sh` to a wrapper that calls the installed binary, and keep only the three configuration files in the other repo. Never copy the tool source.
