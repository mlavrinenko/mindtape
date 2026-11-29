#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Refuse an unsupported keyword with its own workaround",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("stateless",),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

One unsupported keyword draws a hint that cannot work.

+ Declare `[tasks.fields.x-a] type = { type = "string", oneOf = [{ type = "string" }] }`.
+ Run `mt check`.
+ 🔴 It offers a fix that cannot express a union:

```
$ mt check
error: .mindtape/config.toml:2:8: can't parse config: #/oneOf: `oneOf` is not in the subset; a value takes one shape, so write `type` and `properties` instead
```

+ The per-keyword workarounds already exist in `schema_subset::REFUSED`, 23 of them, and nothing calls them. `check`, `ALLOWED`, `REFUSED`, `Walk`, `Place` and `escape` are dead, and the module carries `#![cfg_attr(not(test), allow(dead_code))]`.
+ The two allowlists disagree: `ALLOWED` lists `$ref` and `$defs` as structural, and `parse.rs::refuse_unknown` refuses both.

== Environment

- `mt` built from `main` at `b1828736`, on Linux.
- A scratch project declaring `[tasks.fields.x-a] type = { type = "string", oneOf = [{ type = "string" }] }`.

== TO-BE

- 🟢 A single allowlist covers every keyword a `type` may spell.
- 🟢 An unsupported keyword draws its own workaround, not a generic hint.
- 🟢 `$ref` and `$defs` leave `ALLOWED` for `REFUSED` until `carry-a-ref-in-a-field-type` lands. The refusal then points at the task that will support them.
- 🟢 `schema_subset.rs` loses its `allow(dead_code)` scaffolding.

```
$ mt check
error: .mindtape/config.toml:2:8: tasks.fields.x-a.type: `oneOf` is not in the subset
hint: write `type = ["string","object"]` with `properties` for the shared shape, and a `[[tasks.rules]]` check for the branch rule
```

== Changes

- `crates/mindtape/src/config/schema_subset_tests.rs`: the red test first, `oneOf` drawing its own workaround.
- `crates/mindtape/src/config/value_type/parse.rs`: `refuse_unknown` reads `schema_subset::ALLOWED` and `schema_subset::REFUSED`, and `STRUCTURAL` and `CARRIED` go.
- `crates/mindtape/src/config/schema_subset.rs`: `$ref` and `$defs` move from `ALLOWED` to `REFUSED`. `check`, `Walk`, `Place` and `escape` leave for `carry-a-ref-in-a-field-type`, which reintroduces them with the recursion they serve. The scaffolding goes.

== Out of scope

- Resolving a `$ref`. `carry-a-ref-in-a-field-type` owns it, and it brings back the walk this task removes.
- A union of shapes. `20m` owns `oneOf`.
- The constraint keywords. The validator already reads them, and this task changes only the refusal of a keyword outside the subset.

== Dogfood

Not applicable: this repo doesn't declare a `type` with a keyword outside the subset. The first adopter is a project that reaches for `oneOf` or `$ref` and needs the workaround that works.

== Goals

+ #Helps(adopter, to: explain-itself)[an unsupported keyword draws the workaround that works, not a hint that cannot].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
