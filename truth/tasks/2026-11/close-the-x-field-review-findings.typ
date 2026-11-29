#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Close the x- field review findings",
  kind: "fix",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A review found nine defects no leaf owns.

+ Declare `[tasks.fields.x-scores] type = ["number"]`, then run `mt set <task> x-scores=4`.
+ 🔴 The list shape carries no element type. Every write fails.
+ 🔴 A filter on a path the declared type lacks fails load with no hint.
+ 🔴 `mt help set` omits the field list `mt set --help` prints.
+ 🔴 A dotted path on a scalar root gets the record refusal.
+ 🔴 `type = ["path"]` on a field loads, and its `Path` arms are dead.
+ 🔴 The config page omits `noun`, `default` and `example`.
+ 🔴 Two doc comments describe messages the code does not emit.

```console
$ mt set fix-login-bug x-scores=4
error: tasks/fix-login-bug.typ:2: x-scores: takes a list of numbers, got ("4",)
hint: [tasks.fields.x-scores] declares `type = ["number"]`
```

== Environment

- `main` at 546a07e0, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `[tasks.fields.x-scores] type = ["number"]` and one task holding `(3, 4)`.

== TO-BE

- 🟢 `mt set <task> x-scores=4` writes `x-scores: (4,)` on a `["number"]` field, and `+=` appends a number, because the list shape carries its element type.
- 🟢 A filter on a path the declared type lacks prints its hint. The refusal states the `type` the field declares.
- 🟢 `mt help set` lists the project's fields, the same text `mt set --help` prints.
- 🟢 A dotted path on a scalar root gets the leaf refusal, not the record one.
- 🟢 `type = ["path"]` on a field fails load, and the field-side `Path` arms go.
- 🟢 `www/content/config.typ` documents `noun`, `default` and `example` beside `values`.
- 🟢 Both doc comments describe what the code does.

```toml
[tasks.fields.x-scores]
type = ["number"]
```

```
$ mt set fix-login-bug x-scores=4
set fix-login-bug (Fix login redirect bug): x-scores: (4,)
```

== Changes

- `crates/mindtape/src/model/writable.rs`: `Shape::List` carries the element `ValueType`, or `ListSource::Extra` carries it. `shape_or_refuse` returns a new `WritableError::Leaf` for a dotted path, and the `Atom(Path)` arms go from `shape_of`.
- `crates/mindtape/src/model/writable_render.rs`: `render_shape`, `extra_items` and `held_array` render and read each item through the element type.
- `crates/mindtape/src/model/writable_apply.rs`: the `ValueAtom::Path` arm goes from `extra_hval`.
- `crates/mindtape/src/template/add_slots.rs`: the `Atom(Path)` arm goes from `slot_kind` and `is_string_field`.
- `crates/mindtape/src/config/error.rs`: `ConfigError::Invalid.hint` becomes `Option<String>` and `invalid` carries `problem.hint`.
- `crates/mindtape/src/config/field_names.rs`: `type_problem` refuses `List(Atom(Path))` beside `Atom(Path)`.
- `crates/mindtape-cli/src/cli/parse.rs`: `asks_for_set_help` also matches `help set`.
- `crates/mindtape-cli/src/diag/from_lib.rs`: the `WritableError::Leaf` arm, worded as a record leaf.
- `crates/mindtape-cli/src/diag/hint.rs` and `crates/mindtape/src/filter/problems.rs`: the two doc comments.
- `www/content/config.typ`: `noun`, `default` and `example` in the Extension fields section.
- `crates/mindtape/src/test_support/mod.rs`: a `["number"]` list field in `declared_fields_config()`, so the list path has a fixture.

== Out of scope

- `values`, `default` and `example` as typed literals, and `values` on every type. `accept-values-on-every-scalar-type.typ` owns them.
- Writing a record leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- A required record field that `mt add` cannot fill. `make-a-required-record-field-fillable.typ` owns it.
- `mt add`'s notes pointing at `--set` for an `x-` field. `reach-an-x-field-from-mt-add.typ` closes it.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field of a list type, and the two doc comments are internal. The first adopter is a project whose own field is a list of numbers.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a list field's write goes through its element type. The value that lands is the value the type allows].
+ #Helps(adopter, to: explain-itself)[the path refusal states the `type` that fixes it, and `mt help set` lists the fields the project declared].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the list shape reads its element type from the config instead of assuming a string].
+ #Helps(maintainer, to: match-docs-to-code)[the config page documents every key the Extension fields section accepts].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe).
