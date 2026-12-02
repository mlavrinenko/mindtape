#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Make a required record field fillable",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.7,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: cancelled(
    2026,
    11,
    29,
  )[F owns it: write-a-record-leaf-with-mt-set covers a key the task lacks],
)

== AS-IS

A record field marked `required` is a dead end: `mt add` demands it, and every surface that could fill it refuses.

+ Declare `[tasks.fields.x-box] type = { x = "number", y = "number" }` with `required = true`.
+ Run `mt add --describe`.
+ 🔴 It offers `x-box  string  required`, because `slot_kind(Record)` is `"string"`.
+ 🔴 `--set x-box=...` refuses the name, and `-f` with a nested mapping says `nested mappings are unsupported: 'x-box'`.
+ 🔴 The only way out is to let `mt add` fail, then edit the dict by hand and run `mt check`.

```console
$ mt add "A record task"
error: missing a required slot: 'x-box'
hint: pass each with --set name=value, or with -f
$ mt add "A record task" -f values.yaml
error: nested mappings are unsupported: 'x-box'
```

== Environment

- `main` at 546a07e0, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `[tasks.fields.x-box]` as a record with `required = true`.

== TO-BE

- 🟢 A record field cannot carry `required` until a surface can fill it. The refusal states the hand edit.
- 🟢 `mt add --describe` does not offer a record field as a string slot.

```toml
[tasks.fields.x-box]
type = { x = "number", y = "number" }
required = true
```

```
$ mt check
error: .mindtape/config.toml:12: tasks.fields.x-box: a record field cannot carry `required`
hint: drop `required`, or fill the dict by hand after mt add
```

== Changes

- `crates/mindtape/src/config/field_names.rs`: `field_problems` refuses `required = true` on a `Record`, beside the `values`/`default`/`example` refusal.
- `crates/mindtape/src/template/add_slots.rs`: `required_core_slots` skips a `Record` field, so `mt add` neither demands it nor offers it as a string slot.
- `www/content/config.typ`: the Extension fields section says a record field cannot carry `required` yet.

== Out of scope

- Writing a record leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- Per-leaf rules. `declare-per-leaf-rules-for-an-x-record.typ` owns it.
- A map type. `declare-a-map-type-for-an-x-field.typ` owns it.
- Filling a record field from `-f` with a nested mapping: that needs the dict-key span edit, and it is the leaf above.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is a dict and is not required. The first adopter is a project that declares a record field and marks it required by habit.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a rule the config states is one a surface can satisfy, so `required` never means "hand edit after the command fails"].
+ #Helps(adopter, to: explain-itself)[the refusal states the hand edit instead of leaving the project to discover it from a failed `mt add`].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
