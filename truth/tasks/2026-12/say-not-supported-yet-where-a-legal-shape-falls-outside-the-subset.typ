#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Say not supported yet where a legal shape falls outside the subset",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.95,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(
    2026,
    12,
    1,
  )[forced past failing gate: "mmz --is-fresh --tag gate"],
)

== AS-IS

Five refusals call a legal JSON Schema shape a mistake, or hand the user a library error.

+ 🔴 `crates/mindtape/src/config/value_type/union.rs:106` refuses `{}` with "`type` is missing" and the hint "write `type = \"string\"` or another shape". `{}` is legal and accepts every value.
+ 🔴 `crates/mindtape/src/config/field_names.rs:135` refuses `enum` on a record with "a record's values belong to its leaves; declare each leaf under `type.properties`". `{"type":"object","enum":["a"]}` is legal.
+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:291` refuses `format` on a non-string with "`format` applies to a string, not `integer`". `format` is an annotation, and `{"type":"integer","format":"date"}` is legal.
+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:485` refuses an `enum` holding `null` with "`null` has no spelling in a config". A `$ref` file is JSON, and `{"type":"string","enum":["a",null]}` is legal.
+ 🔴 `crates/mindtape/src/config/schema_validator.rs:230` appends the `jsonschema` crate's own `Display` to the refusal.

```
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-meta.type: #/items: `type` is missing; write `type = "string"` or another shape
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-meta.type: #: not a schema the validator accepts: "(" is not a "regex"
```

== Environment

- `mt` built from `main` at `940b1993`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 Each of the five refusals says "not supported yet" and doesn't suggest another spelling.
- 🟢 The `jsonschema` crate's text never reaches the user.

```
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-meta.type: #/items: an empty schema is not supported yet
```

== Changes

- `crates/mindtape/src/config/value_type/union.rs`: the empty-schema refusal.
- `crates/mindtape/src/config/field_names.rs`: the record-annotation refusal.
- `crates/mindtape/src/config/value_type/parse.rs`: the `format` and `null`-in-`enum` refusals.
- `crates/mindtape/src/config/schema_validator.rs`: a sentence in `mt`'s voice in place of the library text.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: a test for each of the five messages.

== Out of scope

- Supporting any of the five shapes. This task only rewords the refusal.

== Dogfood

The product owner ruled that a legal shape outside the subset says only "not supported yet". A hint that names another spelling reads as "you wrote it wrong", and the user did not.

== Goals

+ #Helps(adopter, to: explain-itself)[a refusal never calls a legal shape a mistake].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
