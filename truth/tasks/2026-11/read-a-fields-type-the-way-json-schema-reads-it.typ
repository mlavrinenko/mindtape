#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a field's type the way JSON Schema reads it",
  kind: "fix",
  priority: ice(
    impact: 8,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

Two keywords mean one thing to `mt` and another to JSON Schema.

+ Declare `[tasks.fields.x-machines] type = { type = "array", items = "string", enum = ["web-1", "web-2"] }`.
+ Write `x-machines: ("web-1", "web-2")`.
+ 🟢 `mt check` accepts it, because `mt` reads `enum` beside `items` as "every entry is in the set".
+ 🔴 JSON Schema reads the same schema as "the array equals one of `"web-1"` and `"web-2"`", which no array satisfies.
+ 🔴 `FieldValidators::build` removes the top-level `enum` before compiling. The validator never sees it.
+ 🔴 `mt` ignores `enum` on a record: `type = { type = "object", properties = { k = "string" }, enum = [{ k = "v" }] }` accepts `(k: "not-v")`.

```
$ mt check
ok: 1 task
```

== Environment

- `mt` built from `main` at `94e97f43`, on Linux.
- A scratch project declaring the two schemas above.

== TO-BE

- 🟢 `mt` reads every keyword the way JSON Schema reads it. `enum` beside `items` constrains the array.
- 🟢 The validator sees the whole schema, `enum` included.
- 🟢 `mt` refuses `enum` beside `items`, with a hint that points at the spelling which constrains each entry.
- 🟢 `mt check` checks `enum` on a record.
- 🟢 A refusal renders the error the validator gives in `mt`'s voice.
- 🟢 A test proves `Shape::accepts` agrees with the validator over a corpus of schema and value pairs.

```
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-machines.type: #/enum: `enum` beside `items` constrains the entire list
hint: write `items = { type = "string", enum = ["web-1", "web-2"] }` to constrain each entry
```

== Changes

- `crates/mindtape/src/config/schema_validator.rs`: `FieldValidators::build` stops removing `enum`.
- `crates/mindtape/src/config/value_type/parse.rs`: `mt` refuses `enum` beside `items`, with the hint.
- `crates/mindtape/src/model/field_descriptor.rs`: `breaches` reads the error the validator gives, and `Descriptor::allowed` stops refusing.
- `crates/mindtape/src/model/field_descriptor_validator_tests.rs`: the agreement corpus, red first.
- `www/content/config.typ`: the `enum` sentence.

== Out of scope

- `path` and `date` atoms. Each expands to `{ type = "string", format = … }`, and a field refuses both.
- The meta-schema check. `FieldValidators::build` already runs it, and it refuses `{ type = "integer", minimum = "x" }`.
- `mt add`'s choice slot. It reads `enum` as a list of literals, which the schema still carries.

== Dogfood

Not applicable: this repo doesn't declare an `x-` field. `examples/` carries the shape.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type is the standard's. A project reads the JSON Schema specification and gets what it says].
+ #Helps(adopter, to: explain-itself)[a refusal spells out the value and the nearest allowed one, instead of dumping the schema].
+ #Helps(adopter, to: run-checks-at-the-write)[`mt check` refuses a value the schema refuses, and accepts one it accepts].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
