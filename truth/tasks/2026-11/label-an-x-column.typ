#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Label an x- column",
  kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

The header derives from the column's key, so a project cannot choose the word its own table shows.

+ Declare `[tasks.fields.x-goals]` and run `mt ls --columns x-goals.product.readable-tasks.effect`.
+ 🔴 The header reads `READABLE-TASKS.EFFECT`: the shortest unambiguous suffix, which is right for a machine and long for a reader.
+ 🔴 A project that calls the leaf `GOAL` has no way to say so.
+ 🔴 A header that collides with a built-in falls back to `X-STATUS`, the technical name the prefix exists to hide.

== TO-BE

- 🟢 A `label` key on `[ls.columns."x-goals.product.readable-tasks.effect"]` sets the header.
- 🟢 A column with no label keeps the shortest-unambiguous-suffix rule.
- 🟢 Config load refuses a label that collides with another visible header, naming both.
- 🟢 `--format csv` keeps the key. A spreadsheet still reads a stable name.

```toml
[ls.columns."x-goals.product.readable-tasks.effect"]
label = "GOAL"
when = "nonempty()"
```

```
$ mt ls --columns slug#,title,x-goals.product.readable-tasks.effect
SLUG#  TITLE                        GOAL
7tw    Build the merge-driver       helps
```

== Changes

- `crates/mindtape/src/config/ls_columns.rs`: `ColumnConfig.label`, and `validate_ls_columns` refusing a label that collides with another visible header.
- `crates/mindtape-cli/src/render/columns.rs`: `headers(&[ColumnId], &Config)` reads the label first, and the suffix rule applies only to a column with none.
- `crates/mindtape/src/config/schema.rs` and `schema/config.schema.json`: the `label` key, regenerated with `MINDTAPE_BLESS=1 cargo test -p mindtape schema_matches_golden`.
- `www/content/cli/ls.typ` and `www/content/config.typ`: the `label` key and the header rule.

== Alternatives

- A `label` on `[tasks.fields]`: one label for every column the field feeds, and a field may feed more than one.
- A per-view label gives a second place to set a column's name.
- No label at all: the suffix rule is right for a machine and long for a reader.

== Out of scope

- A label for a built-in column. Those headers stay fixed.
- A label that changes the CSV key. The key stays the column's name.
- Alignment or width. `CellSpec` has no alignment.

== Dogfood

Not applicable: this repo has no `x-` column. The first adopter is a project whose own field reads better under its own word.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a project's own word heads its own column, instead of a path derived from a key].
+ #Helps(adopter, to: explain-itself)[config load refuses a colliding label, naming both columns].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
