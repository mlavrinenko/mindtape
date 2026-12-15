#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Run the ls conditions on Typst",
  x-kind: "refactor",
  x-priority: (
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 14),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

A listing condition is a second hand-written language with no task and no fields.

+ Run `mt ls`. `filter/condition.rs` parses the condition and `ConditionEnv` answers `on_branch`, `tty`, `env`, `weekday`, `now`, `format` and the four column facts.
+ Run `mt ls --format json`. `format()` is a function because the format is ambient.
+ 🔴 The condition language repeats the operators, the error plumbing and the docs of the filter, and shares none of its values.

== TO-BE

- 🟢 A condition is Typst over one ambient record: `branch`, `tty`, `stdin-tty`, `today`, `format`, `env`, and `column` carrying `empty`, `contested`, `named` and `blocked`.
- 🟢 `on_branch("release/*")` keeps its spelling as a prelude function over `branch`. `weekday()` becomes `today.weekday()`.
- 🟢 `filter/condition.rs` and `condition_env.rs` keep the env struct and delete the parser and the walk.
- 🟢 38 condition tests and 65 ls and column tests are rewritten to the record.

```toml
[[ls.rules]]
when = 'not tty and not column.empty'
```

== Changes

- `crates/mindtape/src/filter/condition.rs`: `Condition::parse` compiles one Typst function of the ambient record. The parser and the walk are deleted.
- `crates/mindtape/src/filter/condition_env.rs`: the struct stays the data, the evaluation moves out.
- `crates/mindtape/src/config/ls.rs`, `ls_columns.rs` and `add.rs`: the call sites pass the record.
- `crates/mindtape/src/filter/condition_tests.rs`: 38 expressions in Typst.
- `.mindtape/config.toml` (`[ls.columns.x-due]`, `[add] verify-when`) and `examples/docs-shapes/.mindtape/config.toml`: the four conditions that spell the old language, in this commit.
- `crates/mindtape/src/filter/condition_env.rs`: as built, the ambient `column` record carries `empty`, not `nonempty`, so a config writes `not column.empty` while `ColumnFacts::nonempty` stays the Rust data. The old condition functions are retired with no compatibility shim; `on_branch("glob")` stays a prelude function over `branch`.


== Out of scope

- Board `hide` expressions: the board task.
- `[add] verify-when`'s own tests beyond the shared parser and the one config line above.

== Dogfood

This repo's `[ls.columns]` and `[[ls.rules]]` blocks are the fixtures.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because the ambient facts a project reads stop needing a second language].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
