#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Render a slot's choices through typ_array",
  kind: "dev",
  priority: ice(
    impact: 2,
    confidence: 0.95,
    ease: 9,
  ),
  difficulty: 1,
  links: (
    (
      task: "render-a-field-the-same-way-in-mt-add-and-mt-set.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "mt", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Fixing the trailing separator in `mt add --describe`'s list example, in the render leaf.
+ 🔴 #raw("crates/mindtape/src/template/add_slots.rs"): `choice_list` joins a slot's `values` with a trailing `, `, so the `slot(...)` call it builds reads `choices: ("alpha", "desk", )` where `typ_array` renders `("alpha", "desk")`.

```
fn choice_list(values: &[String]) -> String {
    values.iter().map(|value| format!("{value:?}, ")).collect()
}
```

`add_slots_tests.rs` pins the output:

```
slot.call.contains("choices: (\"max\", \"agent\", )")
```

A task filed with `--no-verify` keeps the spliced call, and typstyle
normalizes the trailing comma before it lands, so no user sees it today.


== TO-BE

- 🟢 `choice_list` renders through `typ_array`, so a spliced slot call spells
  its choices the way every other array literal in the tree does.

```
x-stage: slot("x-stage", kind: "choice", choices: ("alpha", "desk"))
```


== Changes

- `crates/mindtape/src/template/add_slots.rs`: `choice_list` renders through
  `crate::emit::format::typ_array`.
- `crates/mindtape/src/template/add_slots_tests.rs`: the two assertions drop
  the trailing `, `.


== Out of scope

- The written file. typstyle normalizes the call today, and a user reads the
  same output either way.


== Dogfood

Not applicable: typstyle already normalizes the call before it lands. A user
reads the same file either way.


== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[one array renderer, so a new consumer of the spliced call cannot inherit a second spelling].
+ #Neutral(read-tasks-at-a-glance, run-checks-at-the-write, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).

