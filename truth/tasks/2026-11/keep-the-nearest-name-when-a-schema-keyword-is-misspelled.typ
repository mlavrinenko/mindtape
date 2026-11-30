#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Keep the nearest name when a schema keyword is misspelled",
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

A misspelled schema keyword draws no nearest name.

+ Declare `[tasks.fields.x-a] type = { type = "string", minimun = 1 }`.
+ Run `mt check`.
+ 🔴 The refusal doesn't list a candidate, though `schema_subset::refusal` computes one:

```
$ mt check
error: .mindtape/config.toml:9:8: can't parse config: #/minimun: unknown
keyword: `minimun`; use one of the subset's keywords
```

+ `Shape::deserialize` folds `Problem::text` and `Problem::hint` into the serde message, and drops `Problem::unknown`.
+ `Hint::for_problem` renders `unknown` as `did you mean minimum?`, and the config path never reaches it.

== Environment

- `mt` built from `main` at `236255b2`, on Linux.
- A scratch project declaring `[tasks.fields.x-a] type = { type = "string", minimun = 1 }`.

== TO-BE

- 🟢 A misspelled keyword draws the nearest name, as every other unknown name does.
- 🟢 The suggestion survives the serde boundary the config error crosses.

```
$ mt check
error: .mindtape/config.toml:9:8: can't parse config: #/minimun: unknown
keyword: `minimun`; did you mean minimum?
```

== Changes

- `crates/mindtape/src/config/value_type/tests_refusals.rs`: the red test first, a misspelled keyword drawing `minimum`.
- `crates/mindtape/src/config/value_type/mod.rs`: `Shape::deserialize` folds `Problem::unknown` into the serde message, as it already folds `Problem::hint`.

== Out of scope

- The `hint` fold. It already works.
- A `Problem` carried through the config error. The config error is one string, and this task keeps it one string.
- The 30-name list `Unknown::names` holds. A config error is one line, and the nearest name is the one that helps.

== Dogfood

Not applicable: no config in the tree misspells a schema keyword. The first adopter is a project that writes `minimun` and needs the name it meant.

== Goals

+ #Helps(adopter, to: explain-itself)[a misspelled keyword draws the name the project meant].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
