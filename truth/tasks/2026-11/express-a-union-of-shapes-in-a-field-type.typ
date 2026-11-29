#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Express a union of shapes in a field type",
  kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 3,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A field's type cannot say a value takes one of two shapes.

+ Declare `[tasks.fields.x-goals]` with `type = { type = ["string", "object"], properties = { effect = "string" }, required = ["effect"] }`.
+ 🔴 `enum` applies to both branches, so the string branch cannot say `neutral` alone, and `"anything"` passes where only `"neutral"` should.
+ 🔴 `mt` refuses `oneOf` and `anyOf` at load, so a leaf that is `neutral` bare or `helps[reason]` with a reason has no declaration at all.
+ The refusal is a postponement, not a limit of the format. The eight reads are total over a closed shape enum, and a union makes them partial: `is_scalar` is neither true nor false, `field` follows only one branch, `parse_text` follows only one branch.

== TO-BE

- 🟢 `oneOf` and `anyOf` join the subset, so a leaf is `neutral` bare or `helps[reason]` with a reason.
- 🟢 The eight reads answer a union: `is_scalar` is false, `field` follows the object branch, `parse_text` follows the string branch.
- 🟢 `mt` refuses a union the eight reads cannot answer at load, naming the branch that defeats them.

```toml
[tasks.fields.x-goals]
type = { oneOf = [
  { const = "neutral" },
  { type = "object", properties = { reason = "string" }, required = ["reason"] },
] }
```

== Changes

- `crates/mindtape/src/config/value_type_tests.rs`: the red test first, a union whose branches differ in shape.
- `crates/mindtape/src/config/value_type/subset.rs`: `oneOf` and `anyOf` join the allowlist, and the refusal list loses them.
- `crates/mindtape/src/config/value_type.rs`: the closed shape enum gains a union variant, and the eight reads answer it.
- `www/content/config.typ`: the subset section specifies the union spelling and what the reads answer.
- `CHANGELOG.md`: one `[Unreleased] / Added` entry.

== Alternatives

- Refuse a union forever. The leaf `neutral` bare or `helps[reason]` with a reason then has no declaration, and a project falls back to a `[[tasks.rules]]` check.
- An `mt`-only `one-of` key. It would be a second spelling beside the standard one, which the JSON Schema migration exists to remove.

== Out of scope

- `allOf`, `not` and `if`/`then`/`else`. Each is a separate shape question, and a union is the one the backlog needs.
- Declaring `x-goals` in this repo. The goal system is out of the JSON Schema milestone.
- A union whose branches defeat the eight reads. That stays refused, with the branch named.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field with a union. `examples/` carries the shape.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares a union with the standard keyword, not an `mt`-only spelling].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
