#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read display when as Typst",
  x-kind: "refactor",
  x-priority: (
    impact: 3,
    confidence: 0.95,
    ease: 7,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "swap-every-filter-to-the-typst-record.typ",
  ),
)
== AS-IS

A display rule's `when` parses through `evalexpr`, over a value and a terminal flag.

+ Run `mt ls`. A rule comparing the value with the clock and `!terminal` reads through the display walk.
+ Run `mt config show --resolved`. The rule keeps a string.
+ 🔴 `value` compares under the filter's rules. A boolean, a date and a number each take a branch in Rust.

== TO-BE

- 🟢 `when` is Typst over `value` and `terminal`, with the value already typed: a date is a `datetime`, a boolean a `bool`, a number an `int` or `float`.
- 🟢 `value` and `color` stay literal strings. Only `when` is an expression, which is what the docs already say.
- 🟢 The first-match-wins order and the config-load check keep their behavior, with an error that carries the rule's key.
- 🟢 `now()` becomes `datetime.today()` and `ago("7 days")` a subtraction of `duration`, so the eight configs that spell a rule migrate in this commit.

```toml
display = [{ when = 'value < 3', value = "🟢 junior", color = "green" }]
```

== Changes

- `crates/mindtape/src/config/display.rs`: `DisplayWhen::parse` compiles one query of `value` and `terminal`. The tree walk and its comparison branches go.
- `crates/mindtape/src/config/display_tests.rs`: 32 expressions rewritten, including a date, a boolean and a missing value.
- `.mindtape/config.toml` and the seven example configs that carry a `display`: `priority`, `dsl`, `api-service`, `docs-shapes`, `round-trip`, `typed-choice` and `recurring`.

== Out of scope

- The renderer: `crates/mindtape-cli/src/render/extra.rs` reads the same resolved text.
- A display `value` stays a literal, never computed.

== Dogfood

This repo's `x-due` and `x-difficulty` displays are the fixtures.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a rule over a value is Typst too, not a third dialect].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
