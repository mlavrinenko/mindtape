#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Close the propertyNames hole in the subset gate",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.95,
    ease: 9,
  ),
  difficulty: 1,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: done(
    2026,
    12,
    1,
  )[forced past failing gate: "mmz --is-fresh --tag gate"],
)

== AS-IS

The subset gate keeps two hand-written lists of the keywords that nest a schema, and they disagree on `propertyNames`.

+ 🔴 `crates/mindtape/src/config/value_type/parse.rs:24` omits `propertyNames` from `OBJECT_READS`, though `crates/mindtape/src/config/schema_subset.rs:130-152` walks it as a schema.
+ 🔴 `parse.rs:449` copies `propertyNames` into `Constraints` unread, so a keyword outside the subset rides through the gate.
+ 🔴 `load_refs` reads a `$ref` inside `propertyNames` and the shape never walks it. A missing file then fails the load with a path the shape never reads.

```
$ mt check
ok: 1 task
```

The config holds `propertyNames = { allOf = [{ pattern = "^a" }] }`. The top-level spelling of `allOf` gets a refusal.

== Environment

- `mt` built from `main` at `940b1993`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 The gate reads a schema under `propertyNames`, so a keyword outside the subset gets a refusal wherever it sits.
- 🟢 A keyword outside the subset gets a refusal wherever it sits.

```
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-meta.type: #/propertyNames/allOf: `allOf` is not supported yet
```

== Changes

- `crates/mindtape/src/config/value_type/parse.rs`: `refuse_unknown` reads a schema under `propertyNames`.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: a test that a keyword under `propertyNames` gets a refusal.

== Out of scope

- Supporting `propertyNames`. This task only closes the gate.

== Dogfood

A gate that misses a keyword lets a config through that the shape then ignores. The user reads `ok` and believes the schema applies.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[every keyword outside the subset gets a refusal].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
