#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Carry a choice's literal through the slot engine",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "tooling", "stateless"),
  assignee: "agent",
  status: done(2026, 11, 30),
)

== AS-IS

A choice slot holds its allowed values as strings. Every choice then renders quoted.

+ Declare `slot("k", kind: "choice", choices: (1, 2))`.
+ Fill it with `--set k=1`.
+ 🔴 The file carries `"1"`, because `SlotSpec.choices` is `Option<Vec<String>>` and `render_choice` quotes the caller's text.
+ 🔴 A `number` field's choice then files `"3"`, and the type check refuses it.


== TO-BE

- 🟢 `slot("k", kind: "choice", choices: (1, 2))` renders `1`, not `"1"`.
- 🟢 `SlotSpec.choices` carries literals, so each choice has its own type and `render_choice` renders the matched one.
- 🟢 `discover_slots` parses each choice as a literal, not as a string.
- 🟢 `FillError::BadChoice` lists the choices in their written form.

```
$ mt add "Fix login" -- k=1
wrote tasks/2026-11/fix-login.typ (4kq)
$ grep k: tasks/2026-11/fix-login.typ
  k: 1,
```


== Changes

- `crates/mindtape/src/template/choices.rs`: `parse_literal_array` reads each `choices` entry as a literal, and `literal_source` renders one as the Typst source it spells.
- `crates/mindtape/src/template/mod.rs`: `SlotSpec.choices: Option<Vec<FieldLiteral>>`, and `spec_from_call` parsing each choice as a literal.
- `crates/mindtape/src/template/fill/mod.rs`: `render_choice` and `render_multi_choice` compare and render by the matched literal.
- `crates/mindtape/src/template/fill/error.rs`: `FillError::BadChoice.choices` becomes `Vec<FieldLiteral>`, and its message renders them.
- `crates/mindtape-cli/src/diag/from_lib.rs`: the refusal lists the choices as written, and its did-you-mean reads the same list.


== Alternatives

- A `value_type` on `SlotSpec`: the type comes from the config, so `discover_slots` and the five `fill*` entry points would need the config threaded through them.
- Keep the prompt-only list: `mt add` writes a value `mt check` then refuses.
- A choice over strings only, with the caller quoting: a `number` field would read back as text.


== Out of scope

- A choice over a date range. `choices` names values, not bounds.
- A choice for a record leaf. `mt add` fills a whole field.
- A choice for a list of numbers. `multichoice` follows once `choices` carries literals.


== Dogfood

Not applicable: this repo doesn't declare an `x-` field, and no field here takes a typed choice. `offer-a-typed-choice-slot` is the config-driven half, and it lands in the same commit.


== Goals

+ #Helps(adopter, to: explain-itself)[the slot lists the values it accepts, instead of a refusal after the write].
+ #Helps(adopter, to: run-checks-at-the-write)[the prompt refuses a value outside the set, not `mt check`].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).

