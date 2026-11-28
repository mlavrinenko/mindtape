#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Offer a typed choice slot",
  kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A choice slot renders a quoted string, so a non-string field with `values` has no choice at all.

+ Declare `[tasks.fields.x-points] type = "number"` with `values = [1, 2, 3]`.
+ Run `mt add "Fix login"` and fill the `x-points` slot.
+ 🔴 The slot is `kind: "int"` with the allowed values in the prompt, because `SlotKind::Choice` quotes: a `number` choice would write `"3"` and the type check would then refuse it.
+ 🔴 So `mt add` writes a value `mt check` refuses, and the refusal is post-hoc instead of a choice list.
+ 🔴 `inherit_field_choices` returns `None` for a non-string field, so a template's `kind: "int"` slot inherits nothing.

== TO-BE

- 🟢 `slot("x-points", kind: "choice", choices: (1, 2, 3))` renders `1`, not `"1"`.
- 🟢 `SlotSpec.choices` carries literals, so each choice has its own type and `render_choice` renders the matched one.
- 🟢 `discover_slots` parses each choice as a literal, not as a string.
- 🟢 `field_slot` offers a choice for a non-string field with `values`, and `inherit_field_choices` inherits it.
- 🟢 `FillError::BadChoice` lists the choices in their written form.

```
$ mt add "Fix login"
x-points [1, 2, 3]: 3
wrote tasks/2026-11/fix-login.typ (4kq)
```

== Changes

- `crates/mindtape/src/template/mod.rs`: `SlotSpec.choices: Option<Vec<FieldLiteral>>`, and `spec_from_call` parsing each choice as a literal.
- `crates/mindtape/src/template/fill/mod.rs`: `render_choice` and `render_multi_choice` compare and render by the matched literal.
- `crates/mindtape/src/template/fill/error.rs`: `FillError::BadChoice.choices` becomes `Vec<FieldLiteral>`, and its message renders them.
- `crates/mindtape/src/template/add_slots.rs`: `field_slot` uses `choice` for a non-string field with `values`, and `choice_edits` stops returning `None` for one.
- `crates/mindtape-cli/src/cmd/add/*`: the interactive prompt lists the choices as written.
- `www/content/templates.typ`: the slot kinds table says a choice may hold a number, a bool or a date.

== Alternatives

- A `value_type` on `SlotSpec`: the type comes from the config, so `discover_slots` and the five `fill*` entry points would need the config threaded through them.
- Keep the prompt-only list: `mt add` writes a value `mt check` then refuses.
- A choice over strings only, with the caller quoting: a `number` field would read back as text.

== Out of scope

- A choice over a date range. `choices` names values, not bounds.
- A choice for a record leaf. `mt add` fills a whole field.
- A choice for a list of numbers. `multichoice` follows once `choices` carries literals.

== Dogfood

Not applicable: this repo's only `x-` field is a dict, and a dict takes no slot. The first adopter is a project whose own field is a small closed set of numbers.

== Goals

+ #Helps(adopter, to: explain-itself)[the slot lists the values it accepts, instead of a refusal after the write].
+ #Helps(adopter, to: run-checks-at-the-write)[the prompt refuses a value outside the set, not `mt check`].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
