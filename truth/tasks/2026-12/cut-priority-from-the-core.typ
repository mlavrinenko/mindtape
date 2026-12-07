#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut `priority` from the core",
  x-kind: "refactor",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 3,
  ),
  x-priority: (impact: 5, confidence: 0.9, ease: 3),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 6),
  links: depends-on("ship-a-pack-per-framework.typ"),
)

== AS-IS

The core carries a numeric field with a scale, a classification and a scoring framework a project could declare.

+ 🔴 `crates/mindtape/src/model/mod.rs:49` lists `priority` in `CORE_FIELDS`, and `:96` stores it on `Task`.
+ 🔴 `crates/mindtape/src/config/tasks.rs:56` holds `[tasks.priority]`, and `crates/mindtape/src/config/field_names.rs:20` lists it in `OWN_TABLE_FIELDS`.
+ 🔴 `crates/mindtape/src/model/numeric.rs` holds `NumericField`, `Band`, `Anchor`, `ScaleKind`, `NumValue`, `NumCell` and `InputValue`.
+ 🔴 `crates/mindtape/src/framework/` holds `eval.rs`, `validate.rs`, `frameworks.toml` and their tests.
+ 🔴 `crates/mindtape-cli/src/cmd/add/mod.rs:124` carries `--priority`, and `lib/prelude.typ:766` takes `priority:`.

```
$ mt ls --sort priority
$ mt add --priority 7 ...
```

== TO-BE

- 🟢 `priority` lives in `Task.extras` as `x-priority`, a record of `impact`, `confidence` and `ease`.
- 🟢 The score is `derived.priority`, a collector the `mindtape:ice` pack declares.
- 🟢 `mt ls 'derived.priority >= 7'`, `--sort derived.priority` and `--columns derived.priority` work.
- 🟢 `mt ls --json` and `mt import` carry the record under `extras` and the score under `derived`.
- 🟢 Every removed spelling fails with a hint: a filter, `--columns`, `--sort`, `mt set`, `--set`, `--priority`, a hook, an import map, an open task.
- 🟢 A terminal task keeps `priority:` through `[tasks.retired]`. The 1,236 terminal tasks stay as they are. The open tasks drop `priority:` and keep `x-priority`.
- 🟢 The prelude drops `priority:`, `ice()` and `rice()`. `mt install` writes 0.9.0, and 0.8.0 stays readable.
- 🟢 `numeric.rs` and `framework/` disappear.

```toml
[tasks.retired]
fields = ["assignee", "difficulty", "priority"]
```

```
$ mt ls --sort priority
error: unknown sort field: 'priority'
hint: use derived.priority instead
```

== Changes

- `crates/mindtape/src/model/mod.rs`: drop the field and the `CORE_FIELDS` entry. Read it into `extras`.
- `crates/mindtape/src/model/numeric.rs`: delete the module, and drop its re-exports from `lib.rs`.
- `crates/mindtape/src/framework/`: delete the directory.
- `crates/mindtape/src/config/tasks.rs`, `priority.rs`, `field_names.rs`, `required.rs`, `semantic.rs`, `mod.rs`: drop the table, its rule, the `validate` call and the doc mentions.
- `crates/mindtape/src/config/defaults.toml`: drop `[tasks.priority]`, its bands and `[ls.columns.priority]`.
- `crates/mindtape/src/validate/mod.rs`, `priority.rs`: drop the `check_priority` call and the `required.priority` read.
- `crates/mindtape/src/sort.rs`, `emit/mod.rs`, `model/canonical.rs`, `import_map/mod.rs`, `import_map/priority.rs`, `filter/mod.rs`, `filter/predicates.rs`: drop the core key and the doc mentions.
- `crates/mindtape/src/template/add_slots.rs`, `choices.rs`: drop the priority slot.
- `crates/mindtape-cli/src/cmd/add/mod.rs`, `seed.rs`: drop `--priority`, and refuse it with a hint to `--set x-priority=`.
- `crates/mindtape-cli/src/render/fields.rs`, `columns.rs`, `cmd/set.rs`, `cmd/ls/mod.rs`: drop the `Priority` field and add the `derived.priority` hint to each refusal.
- `crates/mindtape-cli/src/cmd/init/wizard/axes.rs`, `cmd/init/presets/*/config.toml`, `cmd/init/compose.rs`: scaffold `x-priority` instead of `[tasks.priority]`.
- `lib/prelude.typ`: drop `priority:`, `ice()` and `rice()`. `crates/mindtape/src/loader/preludes/0.9.0/prelude.typ`: add the snapshot. `crates/mindtape/src/loader/embedded.rs`: bump `PRELUDE_VERSION` to 0.9.0. `lib/typst.toml`: bump the version.
- `.mindtape/config.toml`: add `priority` to `[tasks.retired]`, and point `[ls.columns]` at `derived.priority`.
- `schema/`: regenerate and bump the output schemas.
- `www/content/`, `examples/` and the templates: migrate to `x-priority` and `derived.priority`.
- `truth/tasks/`: every open task drops `priority:` and keeps `x-priority`.
- `crates/mindtape-cli/tests/it/`: migrate the fixtures.

== Rollback

Revert the commit and the prelude. A task file that wrote `x-priority` keeps the record as an extra the reverted reader ignores. A project that needs the old field back writes `priority:` and drops the declaration.

== Out of scope

- The packs. `ship-the-ice-pack` and `ship-a-pack-per-framework` carry them.
- The docs. `cut-the-priority-docs` carries the page.
- A migration for a project outside this repo. `[tasks.retired]` carries the terminal allowance. An open task migrates with the hint.

== Dogfood

The product owner ruled that the core carries no field a project could declare. `priority` is the last numeric one, and the framework registry beside it is a second formula engine the collector already covers.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own priority and its own score].
+ #Helps(maintainer, to: break-rather-than-hoard)[the core field and the framework registry die together].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
