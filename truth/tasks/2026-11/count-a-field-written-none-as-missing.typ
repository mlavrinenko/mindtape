#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Count a field written none as missing",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 1,
  links: (
    (
      task: "declare-a-type-for-an-x-field.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "mt", "tooling", "stateless"),
  assignee: "agent",
  status: done(2026, 11, 30),
)

== AS-IS

A field written `none` reads as present to `has()` and to `mt check`, and as missing to every comparison.

+ Declare `[tasks.fields.x-machine] required = "!terminal"`.
+ Write `x-machine: none` in an open task.
+ 🔴 `mt check` passes: `fields::held` returns `Some(HVal::Null)` and the required check never fires.
+ 🔴 `mt ls 'has(x-machine)'` returns the task: `fields::walk` answers `Some(&HVal::Null)` and `present` reads that as present.
+ `mt ls 'miss(x-machine)'` returns nothing, because `miss()` is `!has()`.
+ `mt ls 'x-machine == "alpha"'` returns nothing: `fields::from_extra` reads `HVal::Null` as `FieldValue::Missing`.

== TO-BE

- 🟢 `held` returns `None` for `HVal::Null`, so `required` fires and `has()` is false.
- 🟢 `mt check` and `mt ls` agree about one task.
- 🟢 A field written `none` reads as unset everywhere, which is what `from_extra` already says.

```
$ mt check
error: tasks/2026-11/fix-login.typ:3: x-machine: required field is missing
```

== Changes

- `crates/mindtape/src/model/fields.rs`: `walk` returns `None` for a `HVal::Null` leaf. `present`, `extra` and `held` then answer the same way, and a dotted path into a record reads its leaf the same as a bare slot. `keys` names the path it walks, which keeps the file under its line cap.
- `crates/mindtape/src/validate/mod.rs`: `check_field` stays as it is. It already reads `None` as missing.
- `crates/mindtape/src/validate/tests_extras.rs`: the red test first, a required field written `none` reported missing.
- `crates/mindtape/src/filter/extras_tests.rs`: `has()` and `miss()` agree on a field written `none`, and both agree with the value read.

== Out of scope

- `estimate` and `tags`. Neither can hold `HVal::Null`.
- A `none` in a list. `from_extra` already drops it.

== Dogfood

Not applicable: no task in this repo writes `x-goals: none`. The first adopter is a project that writes `none` in a required field to mean unset.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[`mt check` reports a required field written `none` as missing, as `has()` already says].
+ #Helps(adopter, to: explain-itself)[one task reads the same on every surface].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
