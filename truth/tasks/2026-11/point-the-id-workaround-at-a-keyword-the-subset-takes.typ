#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Point the $id workaround at a keyword the subset takes",
  kind: "fix",
  priority: ice(
    impact: 2,
    confidence: 0.9,
    ease: 9,
  ),
  difficulty: 1,
  tags: ("stateless", "found"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
  links: edge(
    "surfaced-by",
    "refuse-an-unsupported-keyword-with-its-workaround.typ",
  ),
)

== AS-IS

Three refused keywords point at a keyword the subset refuses.

+ Declare `[tasks.fields.x-a] type = { "$id" = "x", type = "string" }`.
+ Run `mt check`.
+ 🔴 The workaround names `$ref`, which the subset no longer takes:

```
$ mt check
error: .mindtape/config.toml:9:8: can't parse config: #/$id: `$id` is not in
the subset; write `$ref` with a path relative to the config file
```

+ Following that hint draws a second refusal, and the second one names `carry-a-ref-in-a-field-type`.
+ `$anchor` and `$dynamicRef` carry the same workaround.

== Environment

- `mt` built from `main` at `236255b2`, on Linux.
- A scratch project declaring `[tasks.fields.x-a] type = { "$id" = "x", type = "string" }`.

== TO-BE

- 🟢 `$id`, `$anchor` and `$dynamicRef` each point at a keyword the subset takes today, or the task that adds it.
- 🟢 A workaround never points at a keyword the binary refuses.

```
$ mt check
error: .mindtape/config.toml:9:8: can't parse config: #/$id: `$id` is not in
the subset; write the shape inline until `carry-a-ref-in-a-field-type` lands
```

== Changes

- `crates/mindtape/src/config/schema_subset_tests.rs`: the red test first, each of the three workarounds pointing at a keyword `ALLOWED` holds or the task that adds it.
- `crates/mindtape/src/config/schema_subset.rs`: the `$id`, `$anchor` and `$dynamicRef` workarounds.

== Out of scope

- `$ref` and `$defs`. `carry-a-ref-in-a-field-type` owns them.
- The other 22 workarounds. Each already points at a keyword the subset takes.

== Dogfood

Not applicable: no config in the tree writes `$id`. The first adopter is a project that reaches for `$id` and follows the hint it draws.

== Goals

+ #Helps(adopter, to: explain-itself)[a workaround points at a keyword the binary takes, not one it refuses].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
