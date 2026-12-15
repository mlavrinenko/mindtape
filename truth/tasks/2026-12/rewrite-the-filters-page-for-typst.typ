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
  status: done(2026, 12, 14),
  links: depends-on(
    "check-a-query-when-the-config-loads.typ",
  ),
)
== AS-IS

The filters page documents operators, functions and defaults the binary does not have.

+ Run `just docs::facts`. It requires a note for every name in `filter-functions.json`.
+ Read `www/content/filters.typ`. It describes `&&`, `has` and the default search fields.
+ 🔴 A reader reads about a language the binary does not speak.

== TO-BE

- 🟢 The page uses Typst throughout, with bare fields, `task`, `tasks`, `and`/`or`/`not`, `in`, `regex`, `none`, `.filter`, `.map`, `.len` and `datetime`.
- 🟢 The three remaining functions, `changed`, `touches`, `stale`, get one paragraph each saying why they are not Typst.
- 🟢 Every example is a recorded capture, re-generated, and the function-note files lose the entries that die.

== Source of truth

`crates/mindtape/src/filter/prelude.rs` and the binding list `crates/mindtape/src/expr/bindings.rs` emits.

== Changes

- `www/content/filters.typ` and `www/content/filters/functions.typ`: the Typst fields, operators, text methods, dates, dependency words and git words. The functions page explains why `changed()`, `touches()` and `stale()` are not Typst.
- `www/utils/filter-function-notes.typ` and `www/utils/filter-field-notes.typ`: one note per vocabulary name and field, with `estimate.at(...)`, `status.name` and `in` membership in place of the retired words.
- `www/generate-reference.sh`: the `filters-find` and `filters-stale` captures, regenerated with `just docs::gen`. `www/generate-cli.sh` already records the `mt find` and Typst examples, and its captures regenerate unchanged.
- `skills/mindtape/references/filters.md`: the same language for an agent reader.
- `crates/mindtape/src/config/ls.rs`, `schema.rs` and `tags.rs`: the schema descriptions for `contains-fields`, required filters and tag filters, regenerated with `mt schema --write` and the config golden bless into `schema/config.schema.json` and `schema/output/config-show/13.schema.json`.
- `.config/outdatty.lock`: the changed doc dependents recorded.
- `www/filter-fields.jq`: a declared field's `sortable` follows its schema type, so record roots (`x-goals`, `x-priority`) carry `sortable: false`.
- `crates/mindtape/src/filter/vocabulary.rs` and `crates/mindtape-cli/src/cli/tree_json.rs`: the fact generator emits `ready`, `blocked` and `exists` as `value` kinds, not zero-argument functions.
- As built: `tasks` replaces `count()`, `status` is a status dict, date fields compare with `date(now())` or `datetime.today()`, `count_paths()` stays because the filter prelude exposes it, and every optional field example guards `none`.

== Out of scope

- Conditions, commit rules and hooks pages: their own task.
- Any new function the page would have to invent.

== Dogfood

`mt ls` examples on the page are this repo's own queries. A wrong example fails `just docs::check`.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[because the binary's own prelude generates the page].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
