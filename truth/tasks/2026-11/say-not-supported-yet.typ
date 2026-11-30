#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Say not supported yet instead of a workaround",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 30),
)

== AS-IS

A field's `type` spells a keyword the subset leaves out, and the refusal tells the project to write something else.

+ Declare `[tasks.fields.x-shape] type = { oneOf = [{ type = "string" }, { type = "integer" }] }`.
+ 🔴 `mt check` refuses `oneOf` and offers a spelling of `mt`'s own:

```
$ mt check
error: .mindtape/config.toml:5:8: can't parse config: #/oneOf: `oneOf` is not in the subset; write `type = ["string","object"]` with `properties` for the shared shape, and a `[[tasks.rules]]` check for the branch rule
```

+ `type = ["string","object"]` says the value takes one of two types. `oneOf` says the value matches exactly one of two schemas. The hint points at a shape the standard doesn't define.


== Environment

- `mt` built from `main` at `0912cb60`, on Linux.
- A scratch project declaring the `oneOf` schema above.


== TO-BE

- 🟢 A keyword the subset leaves out draws one sentence: the keyword, and that `mt` doesn't support it yet.
- 🟢 The refusal doesn't offer a spelling of its own.
- 🟢 A keyword a filed task will land keeps a pointer at that task.

```
$ mt check
error: .mindtape/config.toml:5:8: can't parse config: #/oneOf: `oneOf` is not supported yet
```


== Changes

- `crates/mindtape/src/config/schema_subset.rs`: `REFUSED` loses its second column, and `refusal` stops building a hint from it.
- `crates/mindtape/src/config/schema_subset_tests.rs`: `every_workaround_names_a_keyword_the_subset_takes` goes, and `every_refused_keyword_carries_a_workaround` becomes a check that each keyword draws the one sentence.
- `crates/mindtape/src/config/value_type/tests_refusals.rs`: each refusal's expected text.
- `www/content/config.typ`: the sentence about a refused keyword.


== Out of scope

- The nearest-name suggestion for a misspelling. A typo is not a legal keyword, and `mcn` landed that.
- `$ref`, `$defs`, `$id`, `$anchor` and `$dynamicRef`. Each points at `carry-a-ref-in-a-field-type`, which is a promise rather than a workaround.


== Dogfood

Not applicable: this repo has no `x-` field. `examples/` carries the shape.


== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type is the standard's, and a refusal says only that `mt` lacks the keyword].
+ #Helps(adopter, to: explain-itself)[a refusal states what `mt` can't do, instead of steering the project into a shape the standard doesn't define].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).

