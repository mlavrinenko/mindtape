#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Inline the ICE slots in the templates",
  x-kind: "dev",
  x-priority: (
    impact: 5,
    confidence: 0.8,
    ease: 5,
  ),
  x-difficulty: 1,
  tags: ("mt", "tooling", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 9),
)

== AS-IS

Every template binds the three ICE leaves to `#let` names. Every filed task then carries three dead lines.

+ Run `mt add -t fix -f values.yaml`.
+ 🔴 The filed task opens with three bindings nothing reads:

```
#let impact = 4
#let confidence = 0.9
#let ease = 7

#show: task.with(
  ...
  x-priority: (impact: impact, confidence: confidence, ease: ease),
```


== TO-BE

- 🟢 Each template writes the three slots inside `x-priority`. A filed task then reads `x-priority: (impact: 4, confidence: 0.9, ease: 7)`.

```
#show: task.with(
  x-priority: (
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
```


== Changes

- `.mindtape/templates/*.typ`: drop the three `#let` bindings and write each slot inside `x-priority`.


== Out of scope

- The `mt add` slot engine. It already fills a slot in an argument position.


== Dogfood

Every `mt add` in this repo files a task with no dead bindings.


== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a filed task opens with its title, not three bindings nothing reads].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).

