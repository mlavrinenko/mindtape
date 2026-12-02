#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Resolve a $ref against the file that wrote it",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.95,
    ease: 8,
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

A `$ref` inside a referenced file resolves against the config directory, not that file's own directory.

+ Read `crates/mindtape/src/config/value_type/reference.rs`.
+ 🔴 Line 47 passes the caller's `base` down the chain, though the file it just read sits elsewhere.
+ 🔴 `crates/mindtape/src/config/schema_subset.rs:118` does the same in `collect`.
+ 🔴 The module doc states the bug as intent: "Every file the chain reaches resolves against that same directory".
+ 🔴 A cycle refusal says "a `$ref` cycle" and offers no "not supported yet".

```
$ cat .mindtape/schemas/a.json
{"$ref":"b.json"}
$ cat .mindtape/schemas/b.json
{"type":"string"}
$ mt check
error: .mindtape/config.toml:20: tasks.fields.x-meta.type: .mindtape/b.json: no such file; write the path relative to the config file
```

`b.json` sits beside `a.json`. The message blames a path nobody wrote.

== Environment

- `mt` built from `main` at `940b1993`, on Linux.
- A scratch project with `[tasks] roots = ["tasks"]` and one task file.

== TO-BE

- 🟢 A `$ref` inside a referenced file resolves against that file's directory.
- 🟢 A cycle refusal says "not supported yet".

```
$ mt check
ok: 1 task
```

== Changes

- `crates/mindtape/src/config/value_type/reference.rs`: resolve each hop against the file it came from, and reword the cycle refusal.
- `crates/mindtape/src/config/schema_subset.rs`: the same resolution in `collect`.
- `crates/mindtape/src/config/value_type/reference_tests.rs`: a chain that crosses a subdirectory, and a cycle.

== Out of scope

- A `$ref` that points into the same document. `carry-a-ref-in-a-field-type` settled that refusal.

== Dogfood

A schema split across files is the reason `$ref` exists. A project that keeps its schemas in a subdirectory cannot use it.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a schema split across files loads].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
