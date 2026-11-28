#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Show an x- field as an ls column",
  kind: "feat",
  priority: ice(
    impact: 7,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

The config accepts a column name and nothing renders, because the renderer keeps a closed enum of twelve columns.

+ Declare `[tasks.fields.x-machine]` and `[ls.columns.x-machine] when = "nonempty()"`.
+ Run `mt ls --columns slug#,title,x-machine`.
+ 🔴 The table prints `SLUG#  TITLE` and no `MACHINE`: `ColumnId` has no arm for an `x-` name, and `resolve_order` drops it.
+ 🔴 `mt ls --format csv` has no header for it, so a spreadsheet cannot read the field.
+ 🔴 `mt ls --json` carries it under `extras`, and no other surface does.
+ 🔴 A dotted path has no header at all, so a record's leaf cannot reach the table.

== TO-BE

- 🟢 `ColumnId::Extra(String)` carries a declared `x-` name or a dotted path, and `resolve_order` keeps it.
- 🟢 The header is the shortest unambiguous suffix of the key, with the `x-` prefix dropped: `x-machine` reads `MACHINE`, a lone `x-goals.product.readable-tasks.effect` reads `EFFECT`, and two columns ending in `effect` read `PRODUCT.EFFECT` and `PROCESS.EFFECT`.
- 🟢 The cell renders by the field's declared type: a number as its digits, a date through `[ls] date-format`, a bool as `true` or `false`, a list joined, a string as written.
- 🟢 `--format csv` emits the column under its key. A spreadsheet reads the field beside the built-ins.
- 🟢 A bare `mt ls` shows a declared `x-` column only when its `when` holds. The default table stays as it is.

```
$ mt ls --columns slug#,title,x-machine
SLUG#  TITLE                        MACHINE
7tw    Build the merge-driver       alpha
222    Align sidebar dots           beta
```

```
$ mt ls --format csv --columns slug#,title,x-machine
id,title,x-machine
build-the-merge-driver,Build the merge-driver,alpha
align-sidebar-dots,Align sidebar dots,beta
```

== Changes

- `crates/mindtape-cli/src/render/columns.rs`: `ColumnId::Extra(String)`, `Copy` to `Clone`, `key()` returning `&str`, and `ORDER` as a per-run `Vec` with a declared tail before `File`. `from_key` taking the config. `headers(&[ColumnId], &Config)` computing the shortest unique suffix. `cell()` and `facts()` taking `&self`. `visible()` taking `&self` and defaulting an `x-` column's absent `when` to `named()`. `union_order`'s `for &col` and `|&seen|` patterns.
- `crates/mindtape-cli/src/render/table.rs`: `Column` gaining `header: String`, `build_columns` computing the header vector first, `is_flex` taking `&self`, and `is_linked_column` taking `&ColumnId`.
- `crates/mindtape-cli/src/render/output.rs`: `csv_header` borrowing from the id, the `Extra` arm in `csv_value`, the `&ColumnId` call sites, and `render_csv`'s doc comment, which stops saying an `x-` extra has no column.

== Alternatives

- Render every `x-` value as text: a date would print its raw `HVal` and a list its `repr`.
- A `ColumnId` variant per declared field, minted at startup: an enum cannot grow at runtime.
- Keep `Copy` and store an index into a side table: a second lookup for every cell, and the index outlives the table.
- The full path as the header: unambiguous, and long for a reader.

== Out of scope

- Accepting the name. `accept-an-x-field-as-a-column-name.typ` owns the vocabulary.
- A `label` override. `label-an-x-column.typ` owns it.
- Right-aligning a number. `CellSpec` has no alignment, and every column left-aligns today.
- A column for a core field with no `LS_COLUMNS` entry (`kind`, `estimate`, `tags`). Each is its own task.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is an open map, and a column needs a declaration the map type has not yet made possible. The first adopter is a project that tracks a machine or a squad beside its tasks in `mt ls`.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a project's own field reads in the same table as status and due, not only in JSON].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the renderer reads a declared type instead of a Rust arm per field].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
