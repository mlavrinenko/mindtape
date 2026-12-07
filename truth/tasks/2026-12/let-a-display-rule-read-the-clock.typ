#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a display rule read the clock and the terminal flag",
  x-kind: "feat",
  x-priority: (impact: 4, confidence: 0.9, ease: 5),
  x-difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 7),
)

== AS-IS

A display rule reads `value` and literals, and it must replace the cell text.

+ 🔴 `crates/mindtape/src/config/display.rs:37` `DisplayRule.value` is a required `String`, so a rule cannot color a value without replacing it.
+ 🔴 `crates/mindtape/src/config/display.rs:115` `check` refuses every function call and every name but `value`, so `now()` and `terminal` are config errors.
+ 🔴 `crates/mindtape-cli/src/render/extra.rs:94` `displayed` reads `rule.value` alone.

```
$ mt ls --columns title,x-due
error: .mindtape/config.toml:12: tasks.fields.x-due.display[0].when: a display rule has no functions; `now(...)` is not available
```

== TO-BE

- 🟢 `when` reads `now()` and `ago(...)`, the same date calls a filter reads.
- 🟢 `when` reads `terminal`, the task's terminal state, so a rule can skip a closed task.
- 🟢 `value` is optional. Absent keeps the raw cell text and applies the color.
- 🟢 A color-only rule is the general form of the overdue accent.
- 🟢 `now()` or `ago()` on a non-date field is a config error that carries the field's name.
- 🟢 A calendar span reads as a date. A span with hours reads as a timestamp, the same as a filter.
- 🟢 The raw value still backs a filter, a sort, `--json` and CSV.
- 🟢 `mt config show --resolved` prints the rule, and the schema carries the optional `value`.

```toml
[tasks.fields.x-due]
type = "date"
display = [
  { when = "value < ago(\"7 days\") && !terminal", color = "red" },
  { when = "value < now() && !terminal", color = "yellow" },
]
```

```
$ mt ls --columns title,x-due
TITLE                    X-DUE
Ship the login redirect  2026-12-31
```

== Changes

- `crates/mindtape/src/config/display.rs`: allow `now`, `ago` and `terminal` in `check`, and resolve the date calls through `filter::expr::resolve_now_or_literal` at match time.
- `crates/mindtape/src/config/display.rs`: make `value` optional, pass the field's or collector's type to `check` for the non-date refusal, and pass `terminal` through `matches` and `display_for`.
- `crates/mindtape/src/config/display_tests.rs` and `crates/mindtape/src/config/packs_tests_frameworks.rs`: the clock cases, the `terminal` case, the color-only case, and the non-date refusal.
- `crates/mindtape-cli/src/render/extra.rs`: `displayed` falls back to the raw text. `cell` and `derived_cell` pass the task's terminal flag.
- `crates/mindtape-cli/src/render/extra_tests.rs` and `crates/mindtape-cli/src/cmd/ls/tests_derived.rs`: the color-only cell, the terminal case, and the `DisplayRule` literal.
- `schema/config.schema.json`: regenerate.
- `www/content/config/extension-fields.typ`: add a `display` paragraph for a declared field.
- `www/content/rules/collectors.typ`: document `now()`, `ago()`, `terminal` and the optional `value`.

== Alternatives

- A bare `now` variable: simpler to parse, but the filter language spells it `now()`, and two spellings for one date is a trap.
- `value = "{value}"`: a template engine for one placeholder.
- A separate `color-when`: duplicates `when` and splits the rule's condition in two.
- A `status` variable instead of `terminal`: the project's terminal set is the abstraction, and `terminal` is the filter's own word.

== Out of scope

- The `due` cut. `cut-due-from-the-core` reads the color-only rule.
- A formula in `value`. A later task adds it when a project needs a derived label.
- A display rule on a core field. The cut moves the field out first.
- A timestamp field. A date field compares as text, and a span with hours resolves to a timestamp. A project that needs one declares a string field.

== Dogfood

The overdue accent is the first color-only rule. The `due` cut needs it to keep the red date the core renders today, on a non-terminal task.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a date shows its state without a second label].
+ #Helps(adopter, to: adopt-in-one-line)[one display key covers a label and a color].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
