#import "/truth/prelude/2/lib.typ": *

#let impact = 5
#let confidence = 0.9
#let ease = 8

#show: task.with(
  title: "Refuse a sort on a record root",
  x-kind: "fix",
  x-priority: (impact: impact, confidence: confidence, ease: ease),
  x-difficulty: 2,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 8),
)

== AS-IS

A `--sort` on a record root exits 0 and sorts nothing. A listing then looks sorted and isn't.

+ Declare `x-reviewed` as a record with an `at` leaf, then run `mt ls --sort x-reviewed`.
+ 🔴 It exits 0 and lists every task in the default order, with no error:

```
$ mt ls --sort x-reviewed
SLUG#  STATUS  TITLE                   FILE
ewz    todo    Bad key                 tasks/bad-key.typ
ndg    todo    Bad leaf                tasks/bad-leaf.typ
wcw    todo    Fix the login redirect  tasks/fix-the-login-redirect.typ
...
7 of 7 tasks · default view (!terminal && (miss(start) || start <= now()))
```

+ `mt ls --sort x-reviewed.at` orders by the leaf, so the root is the one spelling that silently does nothing.


== Environment

- `mt` 0.6.0 built from `main` at `2199f1cd8`, on Linux.


== TO-BE

- 🟢 `--sort` on a record root exits 2 and lists the leaves it could sort by.
- 🟢 A scalar root still sorts, and a list root still sorts by its joined text.
- 🟢 The refusal reads like the one `--columns` already prints for a record root.

```
$ mt ls --sort x-reviewed
error: unknown sort field: 'x-reviewed'
hint: name a leaf, such as x-reviewed.at
```


== Changes

- `crates/mindtape/src/sort_tests.rs`: the red test first, a record root refused and a scalar leaf accepted.
- `crates/mindtape/src/sort.rs`: `is_sort_field_with` requires the leaf to be a scalar or a list, not a record.
- `crates/mindtape-cli/src/cmd/ls/mod.rs`: the refusal lists the declared leaves.
- `crates/mindtape-cli/tests/it/ls_error_format_e2e.rs`: the message and the hint.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.


== Out of scope

- Sorting a record by its joined text. A record has no order, and a joined text would order by the first leaf's name.
- `--columns` on a record root. It already refuses.


== Dogfood

This repo's `mt ls --sort x-priority` sorts nothing today. After this it refuses and lists `impact`, `confidence` and `ease`.


== Goals

+ #Helps(adopter, to: explain-itself)[`mt` refuses a sort target with no order, and lists the leaves that have one].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).

