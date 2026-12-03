#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut `assignee` from the core",
  x-kind: "refactor",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
  links: depends-on(
    "let-a-declared-field-fill-from-an-env-var.typ",
    "let-a-dictionary-item-hold-properties.typ",
    "source-an-enum-from-a-dictionary.typ",
  ),
)

== AS-IS

The core carries one field a project could declare, and its config table duplicates the declared-field path.

+ 🔴 `crates/mindtape/src/model/mod.rs:52` lists `assignee` in `CORE_FIELDS`, and `:113` stores it on `Task`.
+ 🔴 `crates/mindtape/src/config/assignee.rs` holds `[tasks.assignee]`, and `crates/mindtape/src/config/field_names.rs:23` lists it in `OWN_TABLE_FIELDS`.
+ 🔴 `crates/mindtape/src/model/field_descriptor.rs:216` builds its `Descriptor` by hand.
+ 🔴 `crates/mindtape/src/template/add_slots.rs:121` calls `slots("assignee")`, though the extras loop at `:131` already covers a declared field.
+ 🔴 `crates/mindtape-cli/src/cmd/add/mod.rs:130` carries `--assignee`, and `crates/mindtape/src/config/ls.rs:40` carries the column.

```
$ mt ls --columns title,assignee
TITLE                    ASSIGNEE
Fix the login redirect   agent
```

== TO-BE

- 🟢 `assignee` lives in `Task.extras` as `x-assignee`.
- 🟢 `[dicts.actors]` holds the old `allowed` values and `[[actors]]` properties.
- 🟢 `[tasks.fields.x-assignee]` declares it with `type`, `required`, `examples`, `env`, `noun` and `enum = ["@dicts.actors"]`.
- 🟢 `mt add` asks for it, `mt set x-assignee=` writes it, and `mt ls` filters, sorts and columns it.
- 🟢 `mt ls --json` and `mt import` carry it under `extras`. `--format csv` emits the `x-assignee` header.
- 🟢 Every removed spelling fails with a hint to `x-assignee`: a filter, `--columns`, `--sort`, `mt set`, `--set`, `--assignee`, a hook, an import map and an open task file.
- 🟢 A terminal task keeps `assignee:` through `[tasks.retired]`. An open task migrates in the same commit.
- 🟢 The prelude drops the argument. `mt install` writes 0.7.0, and the 0.6.0 snapshot stays readable.

```
[tasks.fields.x-assignee]
type = { type = "string", enum = ["@dicts.actors"] }
required = "!terminal"
examples = ["agent"]
env = "MINDTAPE_PRINCIPAL"
noun = "assignee"
```

== Changes

- `crates/mindtape/src/model/mod.rs`: drop the field and the `CORE_FIELDS` entry. Read it into `extras`.
- `crates/mindtape/src/model/fields.rs`, `writable.rs`, `writable_apply.rs`, `writable_render.rs`: drop the special cases.
- `crates/mindtape/src/model/field_descriptor.rs`: drop the hand-built descriptor.
- `crates/mindtape/src/config/assignee.rs`: delete it. `config/tasks.rs`, `config/field_names.rs`, `config/required.rs` and `config/semantic.rs`: drop the table, its rule and the `validate_actors` call.
- `crates/mindtape/src/config/ls.rs` and `config/defaults.toml`: move the column to `x-assignee`.
- `crates/mindtape/src/template/add_slots.rs`: drop `slots("assignee")`.
- `crates/mindtape/src/emit/mod.rs`, `model/canonical.rs`, `import_map/mod.rs`: drop the core key.
- `crates/mindtape-cli/src/cmd/add/mod.rs` and `seed.rs`: drop `--assignee`, and refuse it with a hint to `--set x-assignee=`.
- `crates/mindtape-cli/src/render/output.rs` and `columns.rs`: drop `ColumnId::Assignee`.
- `lib/prelude.typ`: drop the argument. `crates/mindtape/src/loader/preludes/0.7.0/prelude.typ`: add the new snapshot. `crates/mindtape/src/loader/embedded.rs`: bump `PRELUDE_VERSION` to 0.7.0 and add 0.7.0 to `PRELUDE_SUPPORTED`. Keep 0.6.0.
- `schema/`: regenerate and bump the output schemas.
- `.mindtape/config.toml`: declare `[dicts.actors]` and `[tasks.fields.x-assignee]`, add `assignee` to `[tasks.retired]`, and migrate the open tasks.
- `truth/tasks/**`: migrate the open tasks to `x-assignee:`.
- `www/content/`, `examples/` and the templates: migrate to `x-assignee`.
- `crates/mindtape-cli/tests/it/`: migrate the fixtures.

== Rollback

Revert the commit and the prelude. A task file that migrated to `x-assignee` keeps the value as an extra. The reverted reader reads `assignee:` again. A project that needs the old field back writes `assignee:` and drops the declaration.

== Out of scope

- The `[[actors]]` cut. A separate task removes the registry. This task moves its values into `[dicts.actors]`.
- The `label` rename. Cancelled. `noun` stays.
- A migration for a project outside this repo. `[tasks.retired]` carries the terminal allowance. An open task migrates with the hint.

== Dogfood

The product owner ruled that the core carries no field a project could declare. `assignee` is the next one. The flagship declares `x-assignee` over `[dicts.actors]` and keeps its views, column, slot and env.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own actor field].
+ #Helps(maintainer, to: break-rather-than-hoard)[an open task migrates, and a terminal task keeps the old spelling].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
