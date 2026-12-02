#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a project retire a field",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

A project has no way to retire a field, and an old terminal task stops reading.

+ 🔴 `crates/mindtape/src/config/tasks.rs` has no `[tasks.retired]` table.
+ 🔴 `lib/prelude.typ:733` `_refuse-unknown-slots` accepts only an `x-<ns>` name beyond the task signature.
+ 🔴 `crates/mindtape/src/model/mod.rs` keeps every extra key the marker carries, so a retired name would reach the canonical output, the emitter and a rule.

```
$ mt check
error: tasks/a.typ:6:3: unexpected argument: old
error: 1 problem in 1 task
```

`drop-kind-from-the-prelude` makes that refusal reach a terminal task's `kind:`.

== TO-BE

- 🟢 `[tasks.retired] fields = ["kind"]` accepts the name on a terminal task.
- 🟢 A terminal task that writes `kind:` loads, and `mt check` ignores its value.
- 🟢 An open task that writes `kind:` fails with a hint to use `x-kind`.
- 🟢 `mt ls --columns kind`, `mt ls 'kind == "fix"'` and `mt set kind=fix` refuse the name.
- 🟢 `mt add` asks for no retired name, and a template that writes one fails.
- 🟢 A retired name that the core names, or that `[tasks.fields]` declares, is a config problem.
- 🟢 `x-kind` stays an ordinary declared field.
- 🟢 The loader drops a retired name from `Task.extras`.
- 🟢 The prelude reads the list from the `mindtape-retired` `sys.inputs` entry.

```
$ mt config show --resolved | grep -A2 'tasks.retired'
[tasks.retired]
fields = ["kind"]
```

== Changes

- `crates/mindtape/src/config/tasks.rs` and `crates/mindtape/src/config/semantic.rs`: add `[tasks.retired]` and refuse a core name and a declared `x-` name. Regenerate `schema/config.schema.json` and edit `schema/output/config-show/5.schema.json` in place.
- `crates/mindtape/src/loader/assemble.rs` and `crates/mindtape/src/validate/candidate.rs`: thread the retired set and the terminal status through the load path. Before `Task::from_marker`, refuse a retired key on an open task and drop it on a terminal task. Cache hits, old preludes, the canonical output, the emitter and the rules then agree.
- `crates/mindtape/src/loader/mod.rs`, `crates/mindtape/src/validate/candidate.rs` and `crates/mindtape-cli/src/cmd/eval.rs`: pass the retired names to every task-file world as the `mindtape-retired` `sys.inputs` entry.
- `lib/prelude.typ`, `crates/mindtape/src/loader/preludes/0.5.0/prelude.typ` and `crates/mindtape-cli/src/cmd/add/`: accept a retired name from the `mindtape-retired` input. The add path refuses a template and a `--set` that write one, even under `--no-verify`.
- `www/content/config.typ`, `CHANGELOG.md` and the tests: document the key and cover each refusal.

== Alternatives

- `[tasks.ignore] fields = [...]`: reads as what `mt` does, rather than what happened to the field.
- `[tasks.retired-fields]`: the same list under a longer key, with no room for a second key beside it.
- `retired = true` inside `[tasks.fields.kind]`: keeps the field declared, and `mt add` and `mt ls` still see it.
- A retired name on an open task lets an author write an unchecked field. The product owner rejected that choke point.

== Rollback

Revert the commit. `[tasks.retired]` becomes an unknown table, a terminal task that writes a retired name stops loading, and every file on disk keeps its shape.

== Out of scope

- The `x-` declaration rule. `refuse-an-undeclared-x-field` carries it.
- The prelude version move. `drop-kind-from-the-prelude` carries it.

== Dogfood

The product owner set the retirement policy. A terminal task keeps the old spelling, and an open task migrates to the field that replaced it. The loader drops the value, and every reader ignores it.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project retires a field with one config line].
+ #Helps(adopter, to: keep-plain-files)[a closed task keeps its file as written].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, explain-itself, keep-changes-safe, match-docs-to-code).
