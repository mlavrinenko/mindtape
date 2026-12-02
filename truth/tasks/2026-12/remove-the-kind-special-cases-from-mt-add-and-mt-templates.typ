#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Remove the kind special cases from `mt add` and `mt templates`",
  x-kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 2),
)

== AS-IS

The CLI keeps the last hardcoded `kind` readers.

+ 🔴 `crates/mindtape-cli/src/cmd/add/mod.rs:126` declares `--kind`, and `crates/mindtape-cli/src/cmd/add/seed.rs:79` writes field `kind`.
+ 🔴 `crates/mindtape-cli/src/cmd/templates.rs:108` reads the literal `kind`. A template that writes `x-kind:` reports `any`.
+ 🔴 After `migrate-the-backlog-to-x-kind`, the flagship templates write `x-kind:`, and the CLI reads the old spelling.

```
$ mt templates
fix  kind: any  8 slots
```

== Environment

- `mt` built from `main` at `ac1dfed4`, on Linux.
- `.mindtape/templates/fix.typ`, which writes `x-kind: "fix"`.

== TO-BE

- 🟢 `mt add` takes its kind from the declared field, as in `mt add --set x-kind=fix`.
- 🟢 `mt templates` lists name, slots and default.
- 🟢 No CLI source names `kind`.

```
$ grep -rn '"kind"' crates/mindtape-cli/src/cmd/add/mod.rs crates/mindtape-cli/src/cmd/add/seed.rs | wc -l
0
$ grep -n 'kind_of\|"kind"' crates/mindtape-cli/src/cmd/templates.rs | wc -l
0
```

== Changes

- `crates/mindtape-cli/src/cmd/add/mod.rs` and `seed.rs`: drop the flag and its field write.
- `crates/mindtape-cli/src/cmd/templates.rs`: drop the kind column and its reader.
- `crates/mindtape-cli/tests/` and `crates/mindtape-cli/src/cmd/templates_tests.rs`: drop the kind cases.
- `schema/output/templates/`: bump the version and regenerate.
- `www/content/cli/templates.typ`: drop the kind column.

== Out of scope

- `mt set x-kind=` and `mt add --set x-kind=`, which stay.
- The wider docs prose about `kind`. The docs tasks carry it.

== Dogfood

The product owner ruled that code purity beats backwards compatibility before 1.0. A CLI that hardcodes a declared field keeps a core special case alive.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the CLI lists the fields a project declares].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
