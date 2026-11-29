#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Offer only a column the validator accepts",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 1,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A column list offers names the same validator refuses.

+ Declare `[tasks.fields.x-goals]` as a record and `[tasks.fields.x-records]` as a list of records.
+ Run `mt ls --columns x-nope`.
+ 🔴 The `use one of:` list includes `x-goals` and `x-records`, and picking either earns a second refusal.
+ 🔴 `mt ls --columns x-records` prints an empty column, the outcome the record-root refusal exists to prevent.
+ 🔴 `www/content/config.typ` presents `[ls.columns."x-goals.product.effect"]` as the way to configure a dotted column, and a bare `mt ls` still shows none.

```console
$ mt ls --columns x-nope
error: unknown column: 'x-nope'
hint: use one of: slug#, status, ready, priority, due, assignee, title, why, children, progress, file, x-goals, x-records
$ mt ls --columns x-goals
error: unknown column: 'x-goals'
hint: name a leaf, such as x-goals.process
```

== Environment

- `main` at 766429ae, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `x-goals` as a record of two records and `x-records` as `[{ a = "string" }]`.

== TO-BE

- 🟢 The `use one of:` list holds only names `is_column` accepts.
- 🟢 A list of records fails as a column, the same as a record root.
- 🟢 The config page says the `when` needs the column named in `--columns`, `[ls] columns-order`, a view or a rule.

```
$ mt ls --columns x-nope
error: unknown column: 'x-nope'
hint: use one of: slug#, status, ready, priority, due, assignee, title, why, children, progress, file
$ mt ls --columns x-records
error: unknown column: 'x-records'
hint: name a leaf, such as x-records.a
```

== Changes

- `crates/mindtape/src/config/ls_columns.rs`: `column_names` filters through `is_column`, so the enumeration and the default tail agree.
- `crates/mindtape/src/config/ls.rs`: `is_column` refuses a type whose `entry_type()` is a `Record`, which covers a record root and a list of records in one test.
- `crates/mindtape/src/config/ls_columns.rs`: `unknown_column`'s record-root hint reads the same guard, so a list of records names a leaf too.
- `www/content/config.typ`: one sentence after the dotted-column snippet, saying the `when` needs the column named.

== Out of scope

- Tailing record leaves in `order()`, so a bare `mt ls` shows a dotted column with no `--columns`. The design does not ask for it.
- A custom column label. `label-an-x-column.typ` owns it.
- A column for a core field with no `LS_COLUMNS` entry. Each is its own task.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is an open map, and the map type has not landed. The first adopter is a project that declares a record field and reads the column list for a name to type.

== Goals

+ #Helps(adopter, to: explain-itself)[a list of names to pick from holds only names that work, so a second refusal never follows the first].
+ #Helps(adopter, to: read-tasks-at-a-glance)[a column that cannot render fails at the name, not printed blank].
+ #Helps(maintainer, to: match-docs-to-code)[the config page says what the `when` needs beside it].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe).
