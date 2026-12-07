#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut `due` from the core",
  x-kind: "refactor",
  x-priority: (impact: 5, confidence: 0.9, ease: 4),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
  links: depends-on("migrate-the-backlog-to-x-due.typ"),
)

== AS-IS

The core carries a date field with a hardcoded accent, a hardcoded sort key and a hardcoded recurrence anchor.

+ 🔴 `crates/mindtape/src/model/mod.rs:47` lists `due` in `CORE_FIELDS`, and `:146` stores it on `Task`.
+ 🔴 `crates/mindtape/src/model/fields.rs:144` builds its `FieldDef` by hand.
+ 🔴 `crates/mindtape/src/model/writable.rs:276` lists it in `WRITABLE`, and `crates/mindtape/src/model/writable_apply.rs:196` and `writable_render.rs:160` carry its branches.
+ 🔴 `crates/mindtape/src/model/canonical.rs:99` carries `due`, and `crates/mindtape/src/emit/mod.rs:116` and `crates/mindtape/src/import_map/mod.rs:96` write it.
+ 🔴 `crates/mindtape/src/sort.rs:332` carries `due` in the default key.
+ 🔴 `crates/mindtape/src/config/ls.rs:34` lists `due` in `LS_COLUMNS`, and `:84` carries `overdue_color`.
+ 🔴 `crates/mindtape/src/config/defaults.toml` carries `[ls.columns.due]`.
+ 🔴 `crates/mindtape-cli/src/render/columns.rs:53` carries `ColumnId::Due`, and `:445` `due_cell` hardcodes the overdue accent.
+ 🔴 `crates/mindtape-cli/src/cmd/add/mod.rs:137` carries `--due`, and `crates/mindtape/src/model/writable.rs:276` lets `mt set` write `due=`.
+ 🔴 `lib/prelude.typ:718` takes `due:`.

```
$ mt ls --sort due
$ mt add --due 2026-12-31 ...
$ mt set tasks/a.typ due=2026-12-31
```

== TO-BE

- 🟢 `due` lives in `Task.extras` as `x-due`.
- 🟢 `[tasks.fields.x-due]` declares `type`, `noun`, `examples` and `display`.
- 🟢 `[ls.columns.x-due]` carries the column, `[ls] default-sort` the sort.
- 🟢 `[ls] default-sort` replaces the built-in chain. The flagship spells it whole.
- 🟢 `[tasks.recur] due-field` names the anchor field, default `x-due`.
- 🟢 `mt ls --json` and `mt import` carry it under `extras`.
- 🟢 CSV emits the `x-due` header.
- 🟢 Every removed spelling fails with a hint to `x-due`: a filter, `--columns`, `--sort`, `mt set`, `--set`, `--due`, a hook, an open task.
- 🟢 A terminal task keeps `due:` through `[tasks.retired]`. An open one migrates in the same commit.
- 🟢 The prelude drops the argument. `mt install` writes 0.10.0, and 0.9.0 stays readable.
- 🟢 `[ls] overdue-color` leaves the config. The display rule carries the color.

```toml
[tasks.fields.x-due]
type = "date"
noun = "due date"
examples = ["2026-12-31"]
display = [
  { when = "value < now() && !terminal", color = "red" },
]

[ls.columns.x-due]
when = "nonempty()"

[ls]
default-sort = ["ready", "derived.priority:desc", "status", "x-due", "id"]

[tasks.retired]
fields = ["assignee", "difficulty", "priority", "due"]
```

```
$ mt ls --columns title,x-due
TITLE                    X-DUE
Ship the login redirect  2026-12-31
```

== Changes

- `crates/mindtape/src/model/mod.rs`, `fields.rs`, `canonical.rs`, `test_support/mod.rs`: drop the field, its `CORE_FIELDS` entry, `FieldDef`, `CanonicalTask` key and `Task` literal. Read it into `extras`.
- `crates/mindtape/src/model/writable.rs`, `writable_apply.rs`, `writable_render.rs`: drop the `due` branches, and add `due` to `removed()` with an `x-due` hint.
- `crates/mindtape/src/emit/mod.rs` and `import_map/mod.rs`: drop the `due` line and mapping.
- `crates/mindtape/src/sort.rs`, `filter/error.rs`, `validate/mod.rs`: drop `due` from `DefaultKey` and the built-in chain, add it to `removed_sort_replacement` and `removed_field_hint`, and route the retired-field refusal through the latter.
- `crates/mindtape/src/config/ls.rs`, `ls_columns.rs`, `defaults.toml`: drop `due` from `LS_COLUMNS` and `overdue_color`, add it to `removed_column`, and drop `[ls.columns.due]` and `[ls] overdue-color`.
- `crates/mindtape-cli/src/render/columns.rs` and `output.rs`: drop `ColumnId::Due`, `due_cell` and the `csv_value` arm. The extra cell applies `display`.
- `crates/mindtape-cli/src/cmd/add/mod.rs`, `target.rs`, `seed.rs`: retire `--due` with `refuse_due`, and drop its seed.
- `crates/mindtape-cli/src/cmd/ls/mod.rs` and `cli/completion/mod.rs`: change the `--sort` hint example to `x-due`, and describe `add due` as removed.
- `lib/prelude.typ`: drop `due:`. `crates/mindtape/src/loader/preludes/0.10.0/prelude.typ`: add the snapshot. `crates/mindtape/src/loader/embedded.rs` and `lib/typst.toml`: bump to 0.10.0.
- `schema/`: regenerate and bump the versions.
- `.mindtape/config.toml`: declare `[tasks.fields.x-due]`, add `due` to `[tasks.retired]`, and add `[ls] default-sort` and `[ls.columns.x-due]`.
- `www/utils/dsl-field-notes.typ`, `www/utils/canonical-field-notes.typ`, `www/utils/filter-field-notes.typ` and `www/content/columns.typ`: drop the `due` note, and give `filter-field-notes.typ` an `x-due` note. The pages assert their note map against the generated facts. `skills/mindtape/references/filters.md`: `due` -> `x-due`.
- `crates/mindtape/src/` and `crates/mindtape-cli/src/`: the unit tests that name `due` drop or migrate the case (`render/columns_tests*.rs`, `render/table_tests.rs`, `cmd/config_resolved_tests.rs`, `cmd/ls/rules_tests.rs`, `cmd/recur/edit_tests.rs`, `model/writable_*_tests.rs`, `sort_*_tests.rs`, `filter/tests.rs`, `config/tests_ls.rs`, `recur/*_tests.rs`, `template/tests_fill.rs`, `rules/typst_tests.rs`, `emit/recur_tests.rs`, `model/canonical_tests.rs`, `loader/tests_prelude.rs`).

== Rollback

Revert the commit and the prelude. A task file that wrote `x-due` needs its declaration kept, or the reverted reader refuses it as an undeclared x-field. A project that needs the old field back writes `due:` and drops the declaration.

== Out of scope

- The clock-aware display. `let-a-display-rule-read-the-clock` carries it.
- The recur anchor field. `let-a-recur-anchor-name-a-field` carries it.
- The examples. `migrate-the-backlog-to-x-due` lands first and moves them to `x-due`.
- The docs prose. `cut-the-due-docs` carries the pages.
- The pack. `ship-the-due-field-in-a-pack` carries the one-line adoption.
- A migration for a project outside this repo. `[tasks.retired]` carries the terminal allowance. An open task migrates with the hint.

== Dogfood

The product owner ruled that the core carries no field a project could declare. `due` is the last date field with hardcoded display, sort and recurrence policy. The flagship declares `x-due` and keeps its column, sort, accent and anchor.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own due date and its own accent].
+ #Helps(maintainer, to: break-rather-than-hoard)[the core field, the render special case and the config key die together].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
