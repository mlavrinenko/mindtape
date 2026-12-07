#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut the due docs to a declared field",
  x-kind: "docs",
  x-priority: (impact: 3, confidence: 0.9, ease: 5),
  x-difficulty: 2,
  tags: ("www", "docs", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
  links: depends-on("cut-due-from-the-core.typ"),
)

== AS-IS

The docs teach `due` as a core field, and the skill and the jq adapters write it.

+ 🔴 `www/content/columns.typ:98` lists `due` in `column-notes`, and the page doesn't show a declared column.
+ 🔴 `www/content/recurring.typ:74` says the `"due"` anchor reads the task's `due`, and `:139` says an `rrule(...)` series counts from it.
+ 🔴 `www/content/cli/set.typ:6` lists `due` among the core fields.
+ 🔴 `www/utils/filter-field-notes.typ:28` and `:29` cite `due < now()` in the `start` and `reviewed` notes.
+ 🔴 `www/content/cli/add.typ:11` and `:17`, `www/content/agents.typ:107`, `www/content/templates/filling.typ:69` and `www/content/hooks/add.typ:46` teach `--due`, `--set due=` and `{due}`.
+ 🔴 `www/utils/demo.typ:152` shows `due:` in the README's computed-field example.
+ 🔴 `www/content/filters.typ:125` calls the overdue accent a marker that reads the same date as `now()`.
+ 🔴 `skills/mindtape/references/` uses `due`.

```
$ jq -r '.fields[].name' www/generated/dsl-fields.json | grep due
# no output
```

== TO-BE

- 🟢 The columns page shows `x-due` as a declared column.
- 🟢 The recurring page documents `[tasks.recur] due-field`.
- 🟢 The set page drops `due` from the core list.
- 🟢 The `start` and `reviewed` notes cite `start < now()`.
- 🟢 The add, agents, filling and hooks pages drop `--due`, `--set due=` and `{due}`.
- 🟢 The filter page calls the overdue accent a display rule on the declared field.
- 🟢 The skill references use `x-due`.
- 🟢 `just docs` and `just check` pass.

```
$ jq -r '.fields[].name' www/generated/dsl-fields.json | grep due
# no output
```

== Source of truth

`www/content/` and `www/utils/` are the prose. `www/generate-*.sh`, `crates/mindtape/src/config/defaults.toml` and `examples/` are the data. The pages must match the config the cut leaves.

== Changes

- `www/content/columns.typ`: show `x-due` in the prose as a declared column.
- `www/content/recurring.typ`: document `[tasks.recur] due-field`, and reword the `"due"` anchor and the `rrule(...)` paragraphs.
- `www/content/cli/set.typ`: drop `due` from the core list.
- `www/utils/filter-field-notes.typ`: change the `start` and `reviewed` examples to `start < now()`.
- `www/content/filters.typ`: reword the "overdue marker" sentence as a display rule on the declared field.
- `www/content/cli/add.typ`: retire `--due` and `--set due=`.
- `www/content/agents.typ`: replace `--due` with `--start` or `--set x-due=`.
- `www/content/templates/filling.typ`: `--set due=` -> `--set x-due=`.
- `www/content/hooks/add.typ`: `{due}` -> `{x-due}`.
- `www/utils/demo.typ`: `due:` -> `x-due:`.
- `www/generated/`: regenerate.
- `skills/mindtape/references/filters.md`, `skills/mindtape/references/add-slots.md` and `skills/mindtape/references/hand-editing.md`: use `x-due`.
- `CHANGELOG.md`: record the cut.

== Out of scope

- The core cut. `cut-due-from-the-core` carries it, and the note maps with it.
- The examples. `migrate-the-backlog-to-x-due` carries them.
- The pack. `ship-the-due-field-in-a-pack` carries the one-line adoption.

== Dogfood

The docs must show the shape the cut leaves. A reader who follows the DSL page should write `x-due`, not a field the core doesn't read.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the pages match the config the cut leaves].
+ #Helps(adopter, to: explain-itself)[a reader gets the declared field and its accent from one page].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, break-rather-than-hoard).
