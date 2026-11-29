#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Report an unknown derived field once",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

One undeclared `derived.<name>` prints twice, in five stored positions.

+ Declare `[tasks.fields.x-team]` and set `required = "len(derived.nope) > 0"`.
+ 🔴 `mt check` prints two errors for the one key:

```
$ mt check
error: .mindtape/config.toml:5: tasks.fields.x-team.required: unknown derived field: derived.nope
error: tasks.fields.x-team.required: unknown field in filter: derived.nope
```

+ The first line is the better one: it carries the file, the line and a `did you mean` hint. The second loses its place, because only the first problem gets one.
+ The five positions are `tasks.rules[].assert`, `tasks.rules[].when`, `required`, `values-when`, `on.flip[].when` and `on.rm[].when`. `views`, `[[ls.rules]]`, the body rules and `[rm]` print once, because the dry run does not cover them.
+ `dfe6152b` made `unknown_derived_refs` read `warnings::filters`, the same list the dry runs cover. The two channels stopped being complementary.

== Environment

`mt check` on a config whose stored filter reads an undeclared `derived.<name>`. The two channels that report it are `unknown_derived_refs` (`crates/mindtape/src/config/semantic.rs:123`) and the dry run in `expr_problem` / `expr_problem_in_set` (`crates/mindtape/src/filter/problems.rs:31`, `:113`).

== TO-BE

- 🟢 One undeclared `derived.<name>` prints once, from the check that carries the file, the line and the nearest declared name.
- 🟢 The dry run stops reporting a name the derived check owns. The two channels never overlap.
- 🟢 `[[on.add]]` keeps its own report, because it is in neither list.

```
$ mt check
error: .mindtape/config.toml:5: tasks.fields.x-team.required: unknown derived field: derived.nope
hint: did you mean derived.changes?
```

== Changes

- `crates/mindtape/src/filter/derived_tests.rs`: the red test first, one problem for a `required` filter that reads an undeclared derived name.
- `crates/mindtape/src/filter/problems.rs`: `expr_problem` and `expr_problem_in_set` drop a `FilterError` whose name is an undeclared `derived.<name>`, so `unknown_derived` owns it.
- `crates/mindtape/src/config/tests.rs`: a config with an undeclared derived name in `tasks.rules[].assert` yields one problem, not two.
- `CHANGELOG.md`: one `[Unreleased] / Fixed` entry.

== Out of scope

- `expr_problem_add`, which covers `[[on.add]]`. That position is in neither list, so it keeps reporting on its own.
- The warning channel. `undeclared_extras` warns about `x-` names, not derived ones.
- The order the two checks run in. Dropping the dry run's report is enough, and reordering `Config::validate` would move every other message.

== Dogfood

This repo's own config declares every derived name it reads. `mt check` stays clean, and the test fixtures carry the repro.

== Goals

+ #Helps(adopter, to: explain-itself)[one refusal per mistake, carrying the file, the line and the nearest declared name].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
