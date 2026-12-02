#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Refuse an undeclared `x-` field",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 2),
)

== AS-IS

The prelude accepts any `x-` name, and the config never confirms it.

+ 🔴 `lib/prelude.typ:733` `_refuse-unknown-slots` accepts every `x-<ns>` name, whether `[tasks.fields]` declares it.
+ 🔴 `crates/mindtape/src/model/fields.rs` `is_extra` answers true for every `x-` name, and sort, columns, filters and `mt set` read it.
+ 🔴 `crates/mindtape/src/import_map/extras.rs` carries every `x-` key from a canonical record into the task.
+ 🔴 An old prelude (0.2.0 through 0.5.0) accepts any `x-` name too, so the marker alone cannot enforce the rule.

```
$ cat tasks/a.typ
#show: task.with(title: "A", x-kind: "fix", x-team: "a")
$ mt check
$ mt ls 'x-team == "a"'
```

Both commands pass, and no config line declares `x-team`.

== Environment

- `mt` built from `main` at `e336f86e`, on Linux.
- A project whose `.mindtape/config.toml` omits `[tasks.fields.x-team]`.

== TO-BE

- 🟢 A task may write an `x-` name only when `[tasks.fields.<name>]` declares it or `[tasks.retired]` lists it.
- 🟢 An undeclared `x-` name fails with a hint to declare it, and the message states the field.
- 🟢 A filter, sort, column or `mt set` refuses an undeclared `x-` name.
- 🟢 `mt import` refuses an undeclared `x-` extra.
- 🟢 The loader allows a retired `x-` name on a terminal task only, and drops its value.
- 🟢 The prelude reads the declared and retired names from the `mindtape-declared` and `mindtape-retired` `sys.inputs` entries, the channel `let-a-project-retire-a-field` adds.

```
$ mt check
error: tasks/a.typ:5:3: undeclared x-field: x-team; declare it in [tasks.fields.x-team]
error: 1 problem in 1 task
```

== Changes

- `lib/prelude.typ` and `crates/mindtape/src/loader/preludes/0.5.0/prelude.typ`: accept an `x-` name only from the allowed set the input carries.
- `crates/mindtape/src/loader/mod.rs`, `crates/mindtape/src/validate/candidate.rs` and `crates/mindtape-cli/src/cmd/eval.rs`: pass the declared names as the `mindtape-declared` `sys.inputs` entry beside the `mindtape-retired` list.
- `crates/mindtape/src/loader/assemble.rs`, `crates/mindtape/src/validate/` and `crates/mindtape/src/import_map/extras.rs`: enforce the declared-or-retired set on cold harvest, cache replay, validation and import. The load path refuses an undeclared `x-` extra, and it applies the open/terminal rule to a retired extra.
- `crates/mindtape/src/sort.rs`, `crates/mindtape/src/config/ls_columns.rs`, `crates/mindtape/src/filter/` and `crates/mindtape/src/model/writable.rs`: read and write only a declared `x-` field.
- `www/content/config.typ`, `www/content/dsl.typ`, `skills/mindtape/references/` and the tests: document the declaration rule and cover each reader.

== Rollback

Revert the commit. An undeclared `x-` name loads again, and every file on disk keeps its shape.

== Out of scope

- The retirement key and the input channel. `let-a-project-retire-a-field` carries them.
- The prelude version move. `drop-kind-from-the-prelude` carries it.

== Dogfood

The product owner ruled that an `x-` name is a declaration, not a free namespace. An undeclared name is a typo or a missing config line, and the write should point at the line.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares the fields it uses].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
