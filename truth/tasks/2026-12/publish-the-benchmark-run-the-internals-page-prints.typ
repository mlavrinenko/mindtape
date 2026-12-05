#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Publish the benchmark run the Internals page prints",
  x-kind: "docs",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("www", "docs", "tooling", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 5),
)

== AS-IS

The Internals page prints a benchmark table that nothing produces.

+ Open `www/content/internals.typ:64` and read the comment above the table.
+ 🔴 It says "Measured by hand: `just bench::run` prints the hyperfine report and saves nothing a page could read". The page types the four cells.
+ 🔴 `internals.typ:91` says `mt ls` went "from 262 ms to 100 ms" on this repo's backlog. No run recorded either number.
+ 🔴 `docs::blocks` reports the file clean, because a `#table` with literal cells is not a block it scans.

`just bench::run` already writes `target/bench/e2e-warm.json` and `e2e-cold.json` through `--export-json`. The numbers exist in `target/`, and `www/generate-facts.sh` does not copy them.

== TO-BE

- 🟢 `just bench::run` writes `www/bench.json`: the fixture size, the date, the machine, and each command's median for the cold and warm arms.
- 🟢 `www/generate-facts.sh` copies it to `www/generated/bench.json`, and `/internals/` renders the table from it.
- 🟢 The page's date and machine come from the same file, so the prose cannot disagree with the cells.
- 🟢 `docs::facts` fails when the page lists a command the record lacks, or the record lists one the page omits.
- 🟢 The 262 ms → 100 ms figure is either recorded in the same file or cut.

```
$ jq -r '.runs[] | "\(.command) \(.median_s)s"' www/generated/bench.json
mt ls 0.09
mt check 0.08
```

== Source of truth

- `www/bench.json`: the recorded run, committed beside the `.jq` sources.
- `.just/bench.just`: the recipe that writes it.
- `www/generated/bench.json`: the slice the page reads.

== Changes

- `.just/bench.just`: `bench::run` writes `www/bench.json` from the two hyperfine exports, with the fixture size, the date and `uname -sm`.
- `www/bench.json`: the first recorded run.
- `www/generate-facts.sh`: copy it to `www/generated/bench.json`. The file is at its 300-line cap. The copy replaces a comment block of the same length.
- `www/content/internals.typ`: the table and the date/machine sentence render from the fact.
- `.just/scripts/check-doc-facts.sh`: one arm, a set difference over the commands in both directions.

== Out of scope

- Running the bench in `just check`. It takes minutes and needs hyperfine. You refresh the record by hand and commit it.
- The criterion suite's own numbers. Only the end-to-end table is on the page.

== Dogfood

`/internals/` is the page this repo's own maintainers read before touching the cache, and the table is the one claim on it that nothing checks.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the table renders the recorded run, and the date and machine come from the same file].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
