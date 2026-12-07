#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Migrate the examples to `x-due`",
  x-kind: "refactor",
  x-priority: (impact: 4, confidence: 0.9, ease: 5),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
  links: depends-on(
    "let-a-display-rule-read-the-clock.typ",
    "let-a-recur-anchor-name-a-field.typ",
  ),
)

== AS-IS

The examples write the core `due:` field, and the docs generators read it.

+ 🔴 `examples/api-service/tasks/*.typ` write `due:` on five tasks.
+ 🔴 `examples/api-service/.mindtape/config.toml:151` and `:158` sort on `due:asc`, `:152` and `:159` list `due` in `columns`, and `:157` filters on `due`.
+ 🔴 `examples/recurring/tasks/*.typ` write `due:` on three tasks, two of them with `anchor: "due"`, and `examples/recurring/.mindtape/config.toml:39` sets `[tasks.recur] rrule = true`.
+ 🔴 `examples/round-trip/tasks/expire-idle-sessions.typ:7` writes `due:`.
+ 🔴 `examples/docs-shapes/.mindtape/config.toml:113` sets `due` in an add hook.
+ 🔴 `crates/mindtape-cli/src/cmd/init/presets/personal/config.toml:78` and `:84` sort on `due:asc`.
+ 🔴 `www/generate-cli.sh:57`, `:60` and `:131`, `www/generate-import-export.sh:75`, `:80`, `:81` and `:89`, `www/generate-packs.sh:67`, `:112` and `:173`, and `www/generate-reference.sh:42` read `due`.
+ 🔴 `truth/tasks/` doesn't write a `due:` field. The two mentions are a scaffold example and a prose command, both on a terminal task.

```
$ grep -rn 'due:' examples/*/tasks/ | wc -l
9
```

== TO-BE

- 🟢 Every example task writes `x-due:`.
- 🟢 Each example config declares `[tasks.fields.x-due]` with `type = "date"`, `noun`, `examples` and the overdue `display` rule.
- 🟢 `examples/recurring` sets `[tasks.recur] due-field = "x-due"`.
- 🟢 The `api-service` views sort, filter and column on `x-due`.
- 🟢 The `docs-shapes` add hook sets `x-due`.
- 🟢 The `personal` init preset declares `x-due` and sorts on `x-due:asc`.
- 🟢 The generators read `x-due`, and the pack fixture declares it.
- 🟢 `mt check` passes.
- 🟢 `just check-examples` and `just docs` pass.

```
$ mt check
ok: 1,253 tasks
```

== Changes

- `examples/api-service/tasks/*.typ`: `due:` -> `x-due:`.
- `examples/api-service/.mindtape/config.toml`: declare `[tasks.fields.x-due]`, and change `due` to `x-due` in both views' `columns`, `sort` and the `this-week` `filter`.
- `examples/recurring/tasks/*.typ`: `due:` -> `x-due:`.
- `examples/recurring/.mindtape/config.toml`: declare `[tasks.fields.x-due]`, and set `[tasks.recur] due-field = "x-due"`.
- `examples/round-trip/tasks/expire-idle-sessions.typ`: `due:` -> `x-due:`.
- `examples/round-trip/.mindtape/config.toml`: declare `[tasks.fields.x-due]`.
- `examples/docs-shapes/.mindtape/config.toml`: declare `[tasks.fields.x-due]`, and change `due` to `x-due` in the add hook.
- `crates/mindtape-cli/src/cmd/init/presets/personal/config.toml`: declare `[tasks.fields.x-due]`, and change both `due:asc` sorts to `x-due:asc`.
- `www/generate-cli.sh`: `has(due)` -> `has(x-due)`, `--sort due:asc` -> `--sort x-due:asc`, and the `mt set` example declares `[tasks.fields.x-due]` in its scratch project before setting `x-due=`.
- `www/generate-import-export.sh`: the export reads `.extras["x-due"]` rather than `.due`, the Taskwarrior adapter reads it from there, and the import scratch project declares `[tasks.fields.x-due]` beside the three tracker fields.
- `www/generate-packs.sh`: `has(due)` -> `has(x-due)`, and the fixture project declares `[tasks.fields.x-due]`.
- `www/generate-reference.sh`: `miss(due)` -> `miss(x-due)`.
- `contrib/jq/import/*.jq` and their fixtures: write `extras.x-due`.
- `crates/mindtape-cli/tests/it/`: every fixture that writes `due:` or filters/sorts on `due` migrates to `x-due` and declares it (`recur_e2e.rs`, `init_e2e.rs`, `check_templates_e2e.rs`, `retired_fields_e2e.rs`, `add_flags_e2e.rs`, `set_e2e.rs`, `add_fields_e2e.rs`, `add_hooks_e2e.rs`, `add_hooks_support.rs`, `import_e2e.rs`, `date_pin_e2e.rs`, `undeclared_x_e2e.rs`, `field_values_e2e.rs`, `first_run_errors.rs`, `write_report_stem_e2e.rs`).

== Rollback

Revert the commit. Every migrated task writes `due:` again, and the views and the generators read it. The core still carries the field, so nothing else changes.

== Out of scope

- The core cut. `cut-due-from-the-core` lands next and removes the field.
- The docs prose. `cut-the-due-docs` carries the pages.
- The pack. `ship-the-due-field-in-a-pack` carries the one-line adoption.

== Dogfood

The examples are the whole migration: the flagship's own backlog doesn't write `due:`. Moving them first makes the cut a pure core change.

== Goals

+ #Helps(maintainer, to: break-rather-than-hoard)[the examples move before the field leaves, and the cut lands green].
+ #Helps(adopter, to: adopt-in-one-line)[the examples show the declared field].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
