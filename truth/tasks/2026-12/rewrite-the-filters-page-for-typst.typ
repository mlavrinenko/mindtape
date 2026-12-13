#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite the filters page for Typst",
  x-kind: "docs",
  x-priority: (
    impact: 4,
    confidence: 0.95,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 11),
  links: depends-on(
    "check-a-query-when-the-config-loads.typ",
  ),
)
== AS-IS

The filters page documents operators, functions and defaults the binary does not have.

+ Run `just docs::facts`. It requires a note for every function in `www/utils/filter-function-notes.typ`, 22 of them.
+ Read `www/content/filters.typ`. It describes `&&`, `has` and the default search fields.
+ 🔴 A reader reads about a language the binary does not speak.

== TO-BE

- 🟢 The page uses Typst throughout, with bare fields, `task`, `tasks`, `and`/`or`/`not`, `in`, `regex`, `none`, `.filter`, `.map`, `.len` and `datetime`.
- 🟢 The three remaining functions, `changed`, `touches`, `stale`, get one paragraph each saying why they are not Typst.
- 🟢 Every example is a recorded capture, re-generated, and the function-note files lose the entries that die.

== Source of truth

`crates/mindtape/src/filter/prelude.rs` and the binding list `crates/mindtape/src/expr/bindings.rs` emits.

== Changes

- `www/content/filters.typ` and `www/content/filters/functions.typ`: the prose and the operator table.
- `www/utils/filter-function-notes.typ`: one note per surviving function, none for a retired word.
- `www/generate-reference.sh` and `www/generate-cli.sh`: the typed expressions and the captures they record.
- `skills/mindtape/references/filters.md`: the same language for an agent reader.
- `schema/config.schema.json` and the `schema/output/config-show/` files: the descriptions the docs copy, regenerated with `mt schema --write`.

== Out of scope

- Conditions, commit rules and hooks pages: their own task.
- Any new function the page would have to invent.

== Dogfood

`mt ls` examples on the page are this repo's own queries. A wrong example fails `just docs::check`.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[because the binary's own prelude generates the page].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
