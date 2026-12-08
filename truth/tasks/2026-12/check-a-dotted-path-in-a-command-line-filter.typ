#import "/truth/prelude/2/lib.typ": *

#let impact = 6
#let confidence = 0.9
#let ease = 6

#show: task.with(
  title: "Check a dotted path in a command-line filter",
  x-kind: "fix",
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 8),
)

== AS-IS

A misspelled leaf in a command-line filter exits 0 and doesn't match anything.

+ Declare `x-reviewed` as a record with an `at` leaf, then run `mt ls 'x-reviewed.when < now()'`.
+ 🔴 It exits 0 and prints an empty table. The table then looks like a filter that worked:

```
$ mt ls 'x-reviewed.when < now()'
SLUG#  TITLE  FILE

0 of 7 tasks · your filter
hint: no task matches; run mt ls '' for every task, or mt config show --resolved for a saved view
```

+ The same typo in a stored filter fails config load. The two spellings then disagree:

```
$ mt ls
error: .mindtape/config.toml:26: views.typo.filter: `x-reviewed.when` is not a field of `x-reviewed`
hint: `x-reviewed` is declared `type = { type = "object", properties = { at = "date", note = "string" } }`
```

+ `mt ls --sort x-reviewed.when` refuses, but its hint points at the core `reviewed` field instead of the declared leaf:

```
$ mt ls --sort x-reviewed.when
error: unknown sort field: 'x-reviewed.when'
hint: did you mean reviewed?
```


== Environment

- `mt` 0.6.0 built from `main` at `2199f1cd8`, on Linux.


== TO-BE

- 🟢 A command-line filter checks every dotted path against the type its root declares, and exits 2 on a miss.
- 🟢 The message is the one a stored filter prints, without the config location.
- 🟢 `--sort` hints the declared leaves, not a core field.
- 🟢 `mt` refuses a path under a scalar leaf the same way, naming the leaf's type.

```
$ mt ls 'x-reviewed.when < now()'
error: `x-reviewed.when` is not a field of `x-reviewed`
hint: `x-reviewed` is declared `type = { type = "object", properties = { at = "date", note = "string" } }`

$ mt ls --sort x-reviewed.when
error: unknown sort field: 'x-reviewed.when'
hint: `x-reviewed` is declared `type = { type = "object", properties = { at = "date", note = "string" } }`
```


== Changes

- `crates/mindtape/src/filter/mod.rs`: `check_declared` runs the path check over every name, not only the root.
- `crates/mindtape/src/filter/problems.rs`: the record-path refusal becomes a function of a name and the config, so a stored filter and a command-line filter print the same message.
- `crates/mindtape-cli/src/cmd/ls/mod.rs`: the `--sort` refusal reads the declared type before the core-field list.
- `crates/mindtape-cli/tests/it/ls_error_format_e2e.rs`: the message and the hint.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.


== Out of scope

- A filter on a core field's property. `status.date` is already checked.
- A filter on a derived field. `derived.<name>` is already checked.
- The `--columns` hint. It already prints the declared type.


== Dogfood

A typo in `mt ls '...'` fails instead of printing an empty table. A filter copied from a listing then can't silently return an empty set.


== Goals

+ #Helps(adopter, to: explain-itself)[`mt` refuses a filter that reads a field it doesn't have, and prints the declared type].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).

