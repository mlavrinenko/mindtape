#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Refuse a column the renderer cannot fill",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 1,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

Two column names pass the validator and print an empty cell.

+ Declare `[tasks.fields.kind] values = ["feat", "fix"]` and `[tasks.fields.x-records] type = [{ a = "string" }]`.
+ Run `mt ls --columns slug#,kind`.
+ 🔴 It prints an empty `KIND` column: `is_column` accepts the name, and `extra()` reads `task.extras`, which never holds `kind`.
+ 🔴 `mt ls --columns x-records` says `name a leaf, such as x-records.a`, and `x-records.a` fails too.

```console
$ mt ls --columns slug#,kind
SLUG#  KIND
y96
hxd
$ mt ls --columns x-records
error: unknown column: 'x-records'
hint: name a leaf, such as x-records.a
$ mt ls --columns x-records.a
error: unknown column: 'x-records.a'
hint: `x-records` is declared `type = [{ a = string }]`
```

== Environment

- `main` at 1930d6ae, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `[tasks.fields.kind]` and `[tasks.fields.x-records] type = [{ a = "string" }]`.

== TO-BE

- 🟢 A declared core field is not a column, because the renderer reads `extras` and a core field never lands there.
- 🟢 A list of records fails with a hint that points at the type, because the type has no column spelling at all.

```
$ mt ls --columns slug#,kind
error: unknown column: 'kind'
hint: columns are slug#, status, ready, priority, due, assignee, title, why, children, progress, file
$ mt ls --columns x-records
error: unknown column: 'x-records'
hint: a list of records has no column; read a leaf in a filter or a sort
```

== Changes

- `crates/mindtape/src/config/ls.rs`: `is_column`'s declared branch requires `fields::is_extra(name)`, so a core field's `[tasks.fields]` entry stops minting a column.
- `crates/mindtape/src/config/ls_columns.rs`: `unknown_column`'s leaf hint fires only when a leaf of the type is a column, so a list of records gets its own wording.
- `crates/mindtape/src/config/ls_columns.rs`: `column_names` keeps its `is_extra` filter, which already excludes a core field.

== Out of scope

- A column for a core field with no `LS_COLUMNS` entry (`kind`, `estimate`, `tags`). Each is its own task.
- A column spelling for a list of records. The map type and per-leaf rules do not cover it either.
- Reading a list of records in a filter. `read-an-x-field-by-its-declared-type.typ` owns the reader, and it reads a leaf of a record, not of a list.

== Dogfood

Not applicable: this repo doesn't declare `[tasks.fields.kind]` or a list of records. The first adopter is a project that narrows `kind` with `values` and then reads the column list for a name to type.

== Goals

+ #Helps(adopter, to: explain-itself)[a hint points at a name that works. A second refusal never follows the first].
+ #Helps(adopter, to: read-tasks-at-a-glance)[a column that cannot render fails at the name, not printed blank].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
