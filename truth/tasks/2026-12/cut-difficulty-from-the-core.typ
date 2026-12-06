#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut `difficulty` from the core",
  x-kind: "refactor",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 3,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: done(2026, 12, 6),
  links: depends-on(
    "let-a-declared-field-carry-a-display.typ",
    "show-a-declared-fields-display-in-the-table.typ",
    "move-the-difficulty-rubric-into-the-budget-pack.typ",
    "cut-the-difficulty-docs.typ",
  ),
)

== AS-IS

The core carries a second numeric field a project could declare.

+ 🔴 `crates/mindtape/src/model/mod.rs:53` lists `difficulty` in `CORE_FIELDS`, and `:110` stores it on `Task`.
+ 🔴 `crates/mindtape/src/config/tasks.rs:59` holds `[tasks.difficulty]`, and `crates/mindtape/src/config/field_names.rs:23` lists it in `OWN_TABLE_FIELDS`.
+ 🔴 `crates/mindtape/src/model/fields.rs:136` builds its `Descriptor` by hand.
+ 🔴 `crates/mindtape/src/template/add_slots.rs:105` calls `slots("difficulty")`, though the extras loop already covers a declared field.
+ 🔴 `crates/mindtape-cli/src/cmd/add/mod.rs:126` carries `--difficulty`, and `crates/mindtape-cli/src/render/fields.rs:77` carries a dead `Difficulty` field.
+ 🔴 `lib/prelude.typ:779` takes `difficulty: none`.

```
$ mt add --difficulty 2 ...
$ mt ls --sort difficulty
```

== TO-BE

- 🟢 `difficulty` lives in `Task.extras` as `x-difficulty`.
- 🟢 `[tasks.fields.x-difficulty]` declares it with `type`, `required`, `examples`, `noun` and `display`.
- 🟢 `mt add` asks for it, `mt set x-difficulty=` writes it, and `mt ls` filters, sorts and columns it.
- 🟢 `mt ls --json` and `mt import` carry it under `extras`. `--format csv` emits the `x-difficulty` header.
- 🟢 Every removed spelling fails with a hint to `x-difficulty`: a filter, `--columns`, `--sort`, `mt set`, `--set`, `--difficulty`, a hook, an import map and an open task file.
- 🟢 A terminal task keeps `difficulty:` through `[tasks.retired]`. An open task migrates in the same commit.
- 🟢 The prelude drops the argument. `mt install` writes 0.8.0, and the 0.7.0 snapshot stays readable.
- 🟢 The budget pack declares `x-difficulty` and reads it.

```toml
[tasks.fields.x-difficulty]
type = { type = "integer", minimum = 0, maximum = 9 }
required = "!terminal"
examples = [3]
noun = "difficulty"
display = [
  { when = "value < 3", value = "🟢 junior", color = "green" },
  { when = "value < 6", value = "🔵 mid", color = "cyan" },
  { when = "value < 9", value = "🟡 senior", color = "yellow" },
  { value = "🔴 staff", color = "red" },
]
```

```
$ mt ls --columns title,x-difficulty
TITLE                    X-DIFFICULTY
Cut the login redirect   🟢 junior
```

== Changes

- `crates/mindtape/src/model/mod.rs`: drop the field and the `CORE_FIELDS` entry. Read it into `extras`.
- `crates/mindtape/src/model/fields.rs`, `writable.rs`, `writable_apply.rs`, `writable_render.rs`, `numeric.rs`: drop the special cases and the doc mentions.
- `crates/mindtape/src/config/tasks.rs`, `field_names.rs`, `required.rs`, `semantic.rs`, `priority.rs`, `mod.rs`: drop the table, its rule, the `validate` call and the doc mentions.
- `crates/mindtape/src/config/defaults.toml`: drop `[tasks.difficulty]` and its anchors.
- `crates/mindtape/src/validate/mod.rs`: drop the `check_numeric` call and the `required.difficulty` read.
- `crates/mindtape/src/sort.rs`, `emit/mod.rs`, `model/canonical.rs`, `import_map/mod.rs`, `import_map/priority.rs`, `filter/mod.rs`: drop the core key and the doc mentions.
- `crates/mindtape/src/template/add_slots.rs`: drop `slots("difficulty")`.
- `crates/mindtape/src/lib.rs` and `test_support/mod.rs`: drop the `difficulty_value` re-export and the `bare_task` field.
- `crates/mindtape-cli/src/cmd/add/mod.rs` and `seed.rs`: drop `--difficulty`, and refuse it with a hint to `--set x-difficulty=`.
- `crates/mindtape-cli/src/render/fields.rs`: drop `Difficulty`.
- `crates/mindtape-cli/src/cmd/init/wizard/axes.rs`, `cmd/init/presets/gated/config.toml` and `cmd/init/compose.rs`: scaffold `x-difficulty` instead of `[tasks.difficulty]`.
- `crates/mindtape-cli/src/cli/completion/mod.rs`: drop the `difficulty` completion.
- `crates/mindtape/src/sort.rs`, `crates/mindtape-cli/src/render/columns.rs`, `crates/mindtape-cli/src/cmd/set.rs`, `crates/mindtape-cli/src/cmd/add/mod.rs`, `crates/mindtape/src/import_map/mod.rs`: add the `x-difficulty` hint to each refusal.
- `lib/prelude.typ`: drop the argument. `crates/mindtape/src/loader/preludes/0.8.0/prelude.typ`: add the new snapshot. `crates/mindtape/src/loader/embedded.rs`: bump `PRELUDE_VERSION` to 0.8.0, repoint `PRELUDE` to 0.8.0, add 0.8.0 to `PRELUDE_SUPPORTED`, and keep the 0.7.0 snapshot. `lib/typst.toml`: bump the version.
- `schema/`: regenerate and bump the output schemas.
- `.mindtape/config.toml`: add `difficulty` to `[tasks.retired]`.
- `truth/tasks/2026-12/`: migrate the five open tasks to `x-difficulty:`.
- `www/content/`, `examples/` and the templates: migrate to `x-difficulty`.
- `crates/mindtape-cli/tests/it/`: migrate the fixtures.

== Rollback

Revert the commit and the prelude. A task file that migrated to `x-difficulty` keeps the value as an extra. The reverted reader reads `difficulty:` again. A project that needs the old field back writes `difficulty:` and drops the declaration.

== Out of scope

- The `display` key. `let-a-declared-field-carry-a-display` carries it.
- The table cell. `show-a-declared-fields-display-in-the-table` carries it.
- The pack. `move-the-difficulty-rubric-into-the-budget-pack` carries the rubric.
- The docs. `cut-the-difficulty-docs` carries the page.
- A migration for a project outside this repo. `[tasks.retired]` carries the terminal allowance. An open task migrates with the hint.

== Dogfood

The product owner ruled that the core carries no field a project could declare. `difficulty` is the next one. The flagship declares `x-difficulty` over the budget pack and keeps its labels, filter, sort, slot and column.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own difficulty field].
+ #Helps(maintainer, to: break-rather-than-hoard)[an open task migrates, and a terminal task keeps the old spelling].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
