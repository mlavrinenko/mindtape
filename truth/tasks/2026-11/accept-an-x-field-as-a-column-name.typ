#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Accept an x- field as a column name",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A column name is a fixed list of eleven. A declared field has no column, and no flag selects one.

+ Declare `[tasks.fields.x-machine]` with `values = ["alpha", "beta"]`.
+ Run `mt ls --columns x-machine`.
+ 🔴 `resolve_columns` refuses it: `LS_COLUMNS` holds eleven built-ins, and `ColumnId` is never consulted.
+ 🔴 Config load refuses `[views.<name>] columns = ["x-machine"]`, by the same list.
+ 🔴 The same list refuses `[[ls.rules]] columns = ["x-machine"]`, so no rule can show the field.
+ 🔴 The same list refuses a dotted path, so a record's leaf has no column either.

== TO-BE

- 🟢 `LS_COLUMNS` stays the built-in list, and a new `is_column(name, fields)` accepts a declared `x-` name beside it.
- 🟢 `--columns x-machine`, `[views.<name>] columns` and `[[ls.rules]] columns` all accept it.
- 🟢 The config accepts a dotted path whose root it declares, resolves it through `ValueType::field`, and refuses a miss.
- 🟢 A column needs a declaration, always: an undeclared `x-` name gets a did-you-mean, and a dotted path with an undeclared root spells out the table to declare.
- 🟢 The config refuses a declared record root with a hint that references a leaf, so `--columns x-goals` never prints an empty column.
- 🟢 `[ls.columns.x-machine] when` decides visibility, the same expression every built-in column takes.
- 🟢 The refusal for an unknown name lists the built-ins and the project's declared `x-` fields.

```toml
[ls.columns.x-machine]
when = "nonempty()"
```

```
$ mt ls --columns slug#,title,x-machine
SLUG#  TITLE                        MACHINE
7tw    Build the merge-driver       alpha
222    Align sidebar dots           beta
```

```
$ mt ls --columns x-machin
error: unknown column: 'x-machin'
hint: did you mean x-machine?
```

== Changes

- `crates/mindtape/src/config/ls_columns.rs`: `validate_ls_columns` takes the declared fields, accepts a declared `x-` name and a dotted path whose root the config declares, and `unknown_column` lists them beside the built-ins.
- `crates/mindtape/src/config/ls.rs`: `LS_COLUMNS` stays the built-in list, and a new `is_column(name, fields)` accepts a declared `x-` name and a dotted path, refusing a record root and a miss.
- `crates/mindtape/src/config/views.rs`: `[views] columns` validates through `is_column`.
- `crates/mindtape/src/config/semantic.rs`: pass `tasks.fields` to `validate_ls_columns`, `validate_ls_rules_with` and `validate_views_with`, and add the hard path check beside `unknown_derived_refs`, iterating `warnings::filters` so the warning and the refusal see one set.
- `crates/mindtape-cli/src/cmd/ls/rules.rs`: `resolve_columns` accepts a declared `x-` name and a dotted path, and `COLUMN_NAMES` becomes a function over the config rather than a constant.

== Alternatives

- A `[ls] extra-columns = ["x-machine"]` list: a second place to say what a column is, beside the `when` every other column already uses.
- Accept any `x-` name, declared or not: a column needs a declared type to render by, and an undeclared one has no type at all.
- Require `[ls.columns.x-machine]` before the name is legal: `--columns x-machine` would then fail on a project that declared the field and nothing else.

== Out of scope

- Rendering the column. `show-an-x-field-as-an-ls-column.typ` owns `ColumnId::Extra` and the cell.
- A `label` override. `label-an-x-column.typ` owns it.
- A column for a field the config does not declare.
- A column for a core field with no `LS_COLUMNS` entry (`kind`, `estimate`, `tags`). Each is its own task.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is an open map, and a column needs a declaration the map type has not yet made possible. The first adopter is a project that tracks a machine or a squad beside its tasks in `mt ls`.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a project's own field reads in the same table as status and due, not only in JSON].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the column vocabulary stops being a Rust constant and becomes the config's own].
+ #Helps(adopter, to: adopt-in-one-line)[a pack carries a field and its column, and a project adopts both with one extends line].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
