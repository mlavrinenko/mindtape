#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a declared field fill from an environment variable",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
)

== AS-IS

A declared field's slot cannot read an environment variable, and the one env-backed slot is the core `assignee`.

+ 🔴 `crates/mindtape/src/model/field_descriptor.rs:109` carries `env: Option<&'static str>`, and only the `assignee` descriptor sets it.
+ 🔴 `crates/mindtape/src/config/tasks.rs` `FieldConfig` has no `env` key.
+ 🔴 `crates/mindtape/src/template/add_slots.rs:301` renders `env` for a slot, but a declared field cannot set it.

```
$ mt add "Fix the login redirect"
x-machine: ...
```

== TO-BE

- 🟢 The field's `env` key names `MINDTAPE_PRINCIPAL` and sets the slot's environment variable.
- 🟢 `mt add` reads the variable for a required declared field, and names it as the value's origin.
- 🟢 An optional field has no slot, so `env` has no effect. The docs say so.
- 🟢 The note gives the field and the env, as `x-machine = agent ([tasks.fields.x-machine] env MINDTAPE_PRINCIPAL)`.
- 🟢 The `Descriptor` borrows the config string. The code doesn't need a `'static` constant.
- 🟢 The docs and the schema carry the key.

```
[tasks.fields.x-machine]
type = "string"
required = "!terminal"
env = "MINDTAPE_PRINCIPAL"
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: add `env: Option<String>`.
- `crates/mindtape/src/model/field_descriptor.rs`: read it and borrow it.
- `crates/mindtape/src/template/add_slots.rs`: carry the borrowed env on `RequiredSlot`.
- `schema/config.schema.json`: regenerate.
- `www/content/config.typ`: document the key.
- `crates/mindtape/src/template/add_slots_tests.rs`: cover a declared field's env.

== Alternatives

- A core `MINDTAPE_PRINCIPAL` constant. Rejected: it hardcodes one field in the binary.
- A `slot(...)` argument in the template. Rejected: the field's requirement is config, and a template that omits the field still needs the env.
- `env` on the field. Chosen: the slot comes from the field. The env belongs there.

== Rollback

Revert the commit. A config that wrote `env` fails with an unknown key, and the `assignee` slot keeps its core constant.

== Out of scope

- The `assignee` cut. A separate task moves the field to `x-assignee`.
- A per-slot env override in a template. The field's env is the only source.

== Dogfood

The product owner ruled that a slot's environment variable is a field property, not a core constant. A project that declares its own actor field declares its own variable.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a declared field fills from the harness without a core constant].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
