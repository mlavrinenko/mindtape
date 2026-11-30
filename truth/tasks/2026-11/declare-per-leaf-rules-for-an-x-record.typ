#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Name the leaf a schema refusal rejects",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A record's leaves carry their own rules, and a refusal spells out the whole record instead of the leaf.

+ Declare `[tasks.fields.x-goals] type = { type = "object", additionalProperties = { type = "object", additionalProperties = { type = "object", properties = { effect = { type = "string", enum = ["helps", "hinders", "neutral"] }, reason = "string" } } } }`.
+ Write `effect: "hlps"` in a task.
+ 🟢 `mt check` refuses it, because the compiled JSON Schema validator reads the leaf's `enum`.
+ 🔴 The refusal spells out the whole record and the whole schema, and never names `effect`.
+ 🔴 The nearest allowed value never reaches the user, though the validator computes it.

```
$ mt check
error: tasks/a.typ:6: x-goals: ("product": ("readable-tasks": ("effect": "hlps", "reason": "typo"))) is outside `type = { type = "object", additionalProperties = { type = "object", additionalProperties = { type = "object", properties = { effect = { type = "string", enum = ["helps", "hinders", "neutral"] }, reason = "string" } } } }`
hint: [tasks.fields.x-goals] declares it
```

== TO-BE

- 🟢 The refusal spells out the leaf's path: `x-goals.product.readable-tasks.effect`.
- 🟢 The message comes from the validator, passed through: `"hlps" is not one of "helps", "hinders" or "neutral"`.
- 🟢 A leaf's rule is the schema's `enum`, `const` or `pattern`. The config doesn't gain a table for a leaf.
- 🟢 A refusal that doesn't point at a leaf, such as a missing `required` key, still reads.

```
$ mt check
error: tasks/a.typ:6: x-goals.product.readable-tasks.effect: "hlps" is not one of "helps", "hinders" or "neutral"
hint: [tasks.fields.x-goals] declares it
```

== Changes

- `crates/mindtape/src/config/schema_validator.rs`: `SchemaValidator::first_error` returns the first `ValidationError`, and `SchemaValidator::refusal` renders its `instance_path` and message as a `Problem`.
- `crates/mindtape/src/model/field_descriptor.rs`: `constraint_problem` renders the refusal the validator gives instead of `is outside `type = …``.
- `crates/mindtape/src/model/field_descriptor_validator_tests.rs`: the red test first, a nested `enum` refusal naming the leaf.
- `www/content/config.typ`: the extension-field section says a leaf's rule is the schema's own keyword.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.

== Alternatives

- A `[tasks.fields.x-goals.fields.product.fields.readable-tasks]` table carrying `values`, `required` and `example`. Rejected: a second spelling beside the schema's own `enum`, and a config surface `mt` keeps in step with JSON Schema by hand.
- A `mt`-only message per keyword. Rejected: the validator already computes the leaf path and the candidate list.
- Refuse the whole record with no leaf. Rejected: the user cannot tell which of eighteen goals is wrong.

== Out of scope

- Writing a leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- A rule on a list leaf's element. The schema's `items` covers it.
- The top-level `enum` strip in `FieldValidators::build`. `Descriptor::allowed` reads the same set and refuses with a nearest-value hint, and `mt add`'s choice slot reads it too.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field. `examples/` carries the shape.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[the write refuses a leaf's value, instead of reading it as a string that happens to be wrong].
+ #Helps(adopter, to: explain-itself)[the refusal spells out the path and the nearest allowed value].
+ #Helps(adopter, to: keep-the-engine-agnostic)[a leaf's rule is a schema keyword, so Rust keeps one validator instead of a checker per record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
