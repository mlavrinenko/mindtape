#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Move the difficulty rubric into the budget pack",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 5,
  ),
  x-difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 6),
  links: depends-on("let-a-declared-field-carry-a-display.typ"),
)

== AS-IS

The budget pack reads the core `difficulty`, and the rubric lives in the core.

+ 🔴 `crates/mindtape/src/packs/budget.toml:66` reads `difficulty >= param("min-difficulty")`.
+ 🔴 `crates/mindtape/src/packs/budget.toml:44` documents `min-difficulty` against the core rubric.
+ 🔴 The pack declares `x-kind` but not `x-difficulty`.

```
$ mt config show --resolved | grep -A2 'tasks.fields.x-difficulty'
# no output
```

== TO-BE

- 🟢 The pack declares `[tasks.fields.x-difficulty]` with the 0..9 integer, `required = "!terminal"`, `examples = [3]`, `noun = "difficulty"`, and the four display rules.
- 🟢 The judgment rule reads `x-difficulty >= param("min-difficulty")`.
- 🟢 A project that extends the pack gets the field, the rule and the labels in one line.
- 🟢 The pack's comment states the rubric as its own, not the core's.
- 🟢 The five open tasks carry both `difficulty:` and `x-difficulty:` until the core cut, so the pack's `required` rule passes.

```toml
[tasks.fields.x-difficulty]
type = { type = "integer", minimum = 0, maximum = 9 }
required = "!terminal"
examples = [3]
noun = "difficulty"
display = [
  { when = "value < 3", value = "🟢 junior", color = "green" },
  { when = "value < 6", value = "🔵 mid", color = "cyan" },
  { when = "value < 9", value = "🟡 senior", color = "yellow" },
  { value = "🔴 staff", color = "red" },
]
```

== Changes

- `crates/mindtape/src/packs/budget.toml`: declare the field, change the rule, and rewrite the comment.
- `truth/tasks/2026-12/*.typ`: add `x-difficulty:` to the five open tasks, keeping `difficulty:` until the core cut.

== Out of scope

- The core cut. `cut-difficulty-from-the-core` removes the core field.
- The docs. `cut-the-difficulty-docs` removes the core rubric from the site.

== Dogfood

The pack owns the rubric. A project that extends the budget pack gets the judgment split without declaring the field itself.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[the budget pack carries the field and the rule].
+ #Helps(maintainer, to: break-rather-than-hoard)[the rubric moves with the rule that reads it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
