#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read an x- field by its declared type",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

The write checks a declared type and the read ignores it, so a filter and a sort see the file's shape.

+ Declare `[tasks.fields.x-points] type = "number"` and write `x-points: 3` in one task and `x-points: "three"` in another.
+ 🔴 `mt ls --sort x-points` ties them, because `cmp_field_value` returns `Equal` for a `Num` against a `Str`.
+ 🔴 `mt ls 'x-points > 3'` compares the string lexicographically, so `"10"` sorts below `"9"`.
+ 🔴 A `list` field ties against every other value, because `FieldValue::List` equals and orders against nothing.
+ 🔴 `mt ls 'x-goals.product.readable-tasks.effect == "helps"'` returns an empty result: `from_extra` takes the whole `HVal`, and a dotted name is not a slot.

== TO-BE

- 🟢 `from_extra` reads the declared type, so a `number` slot never yields `Str` and a `bool` slot never yields `Num`.
- 🟢 `--sort` orders a typed field consistently: numbers numerically, dates as ISO text, a bool as `false` before `true`, a list by its joined text.
- 🟢 A filter comparison reads the same value a sort does, so `x-points > 3` and `--sort x-points` agree.
- 🟢 A dotted path reads a leaf of a record: `x-goals.product.readable-tasks.effect` is a filter and a sort field, declared or not.
- 🟢 An undeclared `x-` name keeps today's reading: the `HVal` variant decides.
- 🟢 A filter that references a path the declared type does not carry fails load, as a `derived` record path already does.

```
$ mt ls 'x-points > 3' --sort x-points:desc --columns slug#,title
SLUG#  TITLE
7tw    Build the merge-driver
222    Align sidebar dots
```

```
$ mt ls 'x-goals.product.readable-tasks.effect == "helps"' --columns slug#,title
SLUG#  TITLE
7tw    Build the merge-driver
```

== Changes

- `crates/mindtape/src/model/fields.rs`: `from_extra` and `extra` take the declared type and walk a dotted path through `HVal::Dict`, and `held` walks the same path so `has()` and `miss()` agree.
- `crates/mindtape/src/filter/predicates.rs`: thread the declared type and the path into the two `from_extra` call sites and into `extra_value`.
- `crates/mindtape/src/filter/context.rs`: pass the config to `extra_value`, which is the call it makes.
- `crates/mindtape/src/sort.rs`: `registry_value` threads the declared type and the path, `cmp_field_value` orders a `FieldValue::List` by its joined text, and `is_sort_field_with` refuses a path the declared type does not carry.
- `crates/mindtape/src/filter/problems.rs`: `undeclared_extras` splits at the first `.` and compares the root, so a dotted path on a declared field stops warning on every load.

== Alternatives

- Read the `HVal` variant and ignore the declaration: a `number` written as `"3"` then compares as text, which is the bug this leaf exists to fix.
- Coerce at the reader: a `number` slot would turn `"three"` into `0`, which hides the mistake instead of reporting it.
- A `FieldValue` variant per declared type: five variants where one reader with a declared type does.
- A `derived` collector per leaf: a second declaration beside the field, and no validation of the field itself.

== Out of scope

- The declaration itself. `declare-a-type-for-an-x-field.typ` owns the key and the refusal.
- A derived field's type. `derived.<name>` already carries a declared `returns`.
- A `date`'s display format. `[ls] date-format` covers every date column.
- `contains()` over a dotted path. `contains_field_names` returns `Vec<&'static str>`, so a name computed at run time is its own change.
- The hard path check in `Config::validate`. `accept-an-x-field-as-a-column-name.typ` owns `semantic.rs`, which it already edits.

== Dogfood

`x-goals` is a three-level open map on 725 closed tasks, and this leaf makes it readable without declaring it: `mt ls 'x-goals.product.readable-tasks.effect == "helps"'` and `--sort x-goals.product.readable-tasks.effect` work on the day it lands.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[one reader honors the declared type instead of a Rust variant per field].
+ #Helps(adopter, to: beat-markdown)[a typed value reaches a filter and a sort as a value, not as whatever the file happened to write].
+ #Helps(adopter, to: read-tasks-at-a-glance)[a record's leaf is a filter and a sort field, so a project's own structure reads without a declaration].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
