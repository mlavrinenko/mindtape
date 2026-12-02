#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Say not supported yet for a legal shape mt refuses",
  x-kind: "fix",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

Seven refusals specify a spelling to write instead, and four call a legal JSON Schema shape illegal.

+ Write `[tasks.fields.x-f] type = { type = "string", format = "email" }`.
+ 🔴 `mt check` says ``'email' is not a format; use `path` or `date` ``. `email` is a standard format.
+ 🔴 `type = true` says `a boolean is not a schema; write type and properties instead`. `true` is a schema.
+ 🔴 `additionalProperties = true` says `write additionalProperties = "string"`. `true` is legal.
+ 🔴 `$schema` naming draft-07 says `write $schema = "…2020-12…", or drop the key`. A draft-07 document is legal.
+ 🔴 `const` beside `enum` says they `cannot both be written`. They can, and both apply.
+ 🔴 `properties` on an array says it `does not apply`. The standard ignores it.

```
$ mt check
error: .mindtape/config.toml:8:8: can't parse config: #/format: 'email' is not a format; use `path` or `date`
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- A scratch project whose config declares each shape above.

== TO-BE

- 🟢 Each of the seven says only that the shape is not supported yet.
- 🟢 None specifies a spelling to write instead.
- 🟢 None calls a legal shape illegal.

```
$ mt check
error: .mindtape/config.toml:8:8: can't parse config: #/format: `email` is not supported yet
```

== Changes

- `crates/mindtape/src/config/value_type/parse.rs`: the `format`, boolean-schema, `additionalProperties`, `$schema`, `const`-beside-`enum` and `properties`-on-array refusals lose their hint and their claim about the standard.
- `crates/mindtape/src/config/field_names.rs`: the `path` refusal says not supported yet.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: each refusal asserted to carry no hint.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.

== Out of scope

- Supporting any of the seven. Each stays refused.
- `$schema` naming a draft other than 2020-12. `refuse-a-schema-that-is-not-draft-2020-12` settled that refusal.

== Dogfood

Not applicable: this repo doesn't declare such a field. `examples/` carries the shapes.

== Goals

+ #Helps(adopter, to: explain-itself)[a refusal says what `mt` cannot do, not what to write instead].
+ #Helps(adopter, to: keep-the-engine-agnostic)[`mt` stops claiming a standard shape is illegal].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
