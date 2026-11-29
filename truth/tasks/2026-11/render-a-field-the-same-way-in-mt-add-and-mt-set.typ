#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Render a field the same way in mt add and mt set",
  kind: "fix",
  priority: ice(
    impact: 7,
    confidence: 0.95,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

Two commands write the same field with two different literals.

+ Declare `[tasks.fields.x-points] type = "number"` and `[tasks.fields.x-ship] type = ["date"]`.
+ Run `mt set <task> x-points=3` and `mt add "Probe" --set x-points=3 --print`.
+ 🔴 `mt set` writes `x-points: 3` and `mt add` writes `x-points: 3.0`.
+ 🔴 `mt add` writes a `["date"]` list as `("2026-3-3",)`, a string where the config declares a date.
+ 🔴 `mt add --describe` shows `e.g. ("max", "ana", )`, with a trailing comma and space.

```console
$ mt set 596 x-points=3
set 596 (Build the merge-driver): x-points: 3
$ mt add "Probe" --set x-points=3 --print
  x-points: 3.0,
$ mt add "Probe" --set x-ship=2026-3-3 --print
  x-ship: ("2026-3-3",),
```

== Environment

- `main` at 766429ae, `mt` built with `just build-mt`, on Linux.
- A scratch project declaring `x-points` as a `number` and `x-ship` as a `["date"]`.

== TO-BE

- 🟢 Both commands render a field through one function. A whole number reads `3` and a date reads `on(y, m, d)` on either.
- 🟢 A `["date"]` list holds dates, not strings.
- 🟢 `mt add --describe` shows `e.g. ("max", "ana")`.
- 🟢 `mt set --help` says what a bool, a date and a list field take.
- 🟢 A list holding an unreadable item renders the readable ones, with no dangling separator.
- 🟢 `mt add`'s unknown-key hint names a command that lists the fields.

```
$ mt add "Probe" --set x-points=3 --print
  x-points: 3,
$ mt add "Probe" --set x-ship=2026-3-3 --print
  x-ship: (on(2026, 3, 3),),
```

== Changes

- `crates/mindtape/src/model/writable_render.rs`: `extra_literal` descends with `ty.entry_type()` and renders each item through `atom_literal`, the function `render_shape` already uses, so the two paths cannot drift again.
- `crates/mindtape/src/model/field_descriptor.rs`: `example_source` renders a list through `crate::emit::format::typ_array` instead of joining by hand.
- `crates/mindtape/src/model/field_descriptor_tests.rs`: the example test asserts `(1, 2)`.
- `crates/mindtape-cli/src/cmd/add/values_ops.rs`: the unknown-key hint points at a command that lists the fields.
- `crates/mindtape-cli/src/cmd/set.rs`: the help annotates a bool, a date and a list beside the number it already annotates.
- `crates/mindtape-cli/src/render/extra.rs`: the cell drops an unreadable item instead of joining an empty one.

== Out of scope

- A range check on a date. `mt set x-ship=2026-13-45` reports a Typst load error, and the core `due` field does the same. Pre-existing.
- The typed choice slot. `offer-a-typed-choice-slot.typ` owns it.
- `mt add --describe` listing the writable fields. The hint names `mt set --help` instead, which lists them today.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field of a list type. The first adopter is a project whose own field is a list of dates or numbers, and which files a task with `mt add` and later edits it with `mt set`.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a list of dates holds dates. The file matches the type the config declares].
+ #Helps(adopter, to: explain-itself)[the example a user copies is a literal the field accepts, and the help says what each shape takes].
+ #Helps(adopter, to: keep-the-engine-agnostic)[one renderer serves both commands, so a new field type reaches both at once].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
