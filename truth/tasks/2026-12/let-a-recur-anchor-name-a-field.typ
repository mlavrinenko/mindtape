#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a recur anchor name a field",
  x-kind: "feat",
  x-priority: (impact: 4, confidence: 0.9, ease: 4),
  x-difficulty: 2,
  tags: ("mt", "stateful"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
)

== AS-IS

The `"due"` anchor reads `Task.due` directly, so a project cannot anchor a recurrence on a field it declares.

+ 🔴 `crates/mindtape/src/recur/dates.rs:96` `next_date` compares `effective_anchor` to the literal `"due"`.
+ 🔴 `crates/mindtape-cli/src/cmd/recur/mod.rs:132` reads `task.due`.
+ 🔴 `crates/mindtape-cli/src/cmd/recur/edit.rs:66` writes the literal `"due"`.
+ 🔴 `crates/mindtape/src/recur/mod.rs:156` hardcodes `anchors = ["completion", "due"]`.

```
$ mt recur tasks/a.typ
spawned tasks/a-2027-01-05.typ (due 2027-01-05)
# the next date counts from today, not from x-due
```

== TO-BE

- 🟢 `[tasks.recur] due-field = "x-due"` names the declared date field the `"due"` anchor reads.
- 🟢 The `"due"` policy name stays. The field is config.
- 🟢 A task that uses `anchor: "due"` without the field declared fails `mt check` with a hint naming `tasks.recur.due-field`.
- 🟢 `mt recur` reads and writes the configured field.
- 🟢 `mt recur --skip` and `--advance` shift the configured field.
- 🟢 The `rrule(...)` date anchor reads the same field.
- 🟢 `mt config show --resolved` prints the key, and the schema carries it.

```toml
[tasks.recur]
due-field = "x-due"
```

```
$ mt recur tasks/a.typ
spawned tasks/a-2027-01-05.typ (due 2027-01-05)
```

== Changes

- `crates/mindtape/src/recur/mod.rs`: add `due_field: String` to `RecurConfig`, default `"x-due"`.
- `crates/mindtape/src/recur/policy.rs`: check `due-field` is non-empty.
- `crates/mindtape/src/config/semantic.rs`: call the check.
- `crates/mindtape/src/recur/dates.rs`: rename `next_date`'s `due` parameter to `anchor_date`, since it reads the configured field.
- `crates/mindtape/src/validate/recur.rs`: when `effective_anchor` resolves to `"due"` (an `rrule(...)` always does), check the configured field is a declared date. Push a violation naming `tasks.recur.due-field`.
- `crates/mindtape-cli/src/cmd/recur/mod.rs`: read the configured field from `task.extras`, and refuse an undeclared field with a hint to `[tasks.fields.x-due]`.
- `crates/mindtape-cli/src/cmd/recur/edit.rs`: write the configured field name.
- `crates/mindtape-cli/src/cmd/recur/tests.rs`, `crates/mindtape-cli/src/cmd/recur/tests_advance.rs` and `crates/mindtape-cli/src/cmd/recur/edit_tests.rs`: the configured-field cases.
- `schema/config.schema.json`: regenerate.
- `www/content/recurring.typ`: document the key.

== Alternatives

- `anchor-fields = { due = "x-due" }`: generalizes to more anchors, but one date anchor is all the engine has.
- `anchor: "x-due"` directly: uniform, but breaks the `"due"` policy name and the `anchors` list.
- A per-task `anchor-field`: the project owns the field. The config owns the name.
- A `due-field` default of `"due"`: keeps a project that never migrates working, but names a field the cut removes, so the first `mt recur` fails with a worse message.

== Rollback

Revert the commit. The `"due"` anchor reads `Task.due` again, and a config that wrote `due-field` fails to load. A task file doesn't change.

== Out of scope

- The `due` cut. `cut-due-from-the-core` removes the core field.
- A second date anchor. The engine has one.
- A per-task anchor field name. The project owns the field.

== Dogfood

The `due` cut needs the anchor to name a declared field. The flagship sets `due-field = "x-due"` and keeps its recurrence examples.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project anchors a recurrence on its own date field].
+ #Helps(maintainer, to: break-rather-than-hoard)[the core field leaves without losing the anchor].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
