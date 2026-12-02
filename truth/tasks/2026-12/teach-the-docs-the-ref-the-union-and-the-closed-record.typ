#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Teach the docs the $ref, the union and the closed record",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("docs", "www", "stateless"),
  assignee: "agent",
  status: done(
    2026,
    12,
    1,
  )[forced past failing gate: "mmz --is-fresh --tag gate"],
)

== AS-IS

The config page omits three things it reads and states one thing wrongly.

+ Read `www/content/config.typ`.
+ 🔴 `grep '\$ref' www/content/ skills/ docs/src/` finds nothing, though `examples/typed-choice` declares `type = { "$ref" = "schemas/x-points.json" }`.
+ 🔴 The page never says a record is closed unless `additionalProperties` opens it.
+ 🔴 The page lists `path` and `date` as atoms beside `string`, though a `type` array refuses both.
+ 🔴 The page says `parse_text` follows the string branch of a union. It follows the scalar branch.
+ 🔴 The page says a refusal spells out the path to the leaf, which a union's record branch does not.

```
$ grep -rn '\$ref' www/content/ skills/ docs/src/
(no output)
```

== Environment

- `mt` built from `main` at `7a5f0d0a`, on Linux.
- `www/content/config.typ`, `www/content/rules.typ` and `www/content/filters.typ`.

== TO-BE

- 🟢 The page says a `$ref` names a schema file, resolved against the config file's directory.
- 🟢 The page says a record is closed unless `additionalProperties` opens it.
- 🟢 The page says `path` and `date` are bare-string shorthands, and a `type` array spells `"string"` with `format`.
- 🟢 The page says `parse_text` follows the scalar branch.
- 🟢 The page's leaf-path claim holds for a union.

```
$ grep -n '\$ref' www/content/config.typ
www/content/config.typ:512:type = { "$ref" = "schemas/x-points.json" }
```

== Changes

- `www/content/config.typ`: the `$ref` paragraph, the closed-record sentence, the shorthand note, and the union reads.
- `.config/outdatty.lock`: re-record the pages that change.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.

== Out of scope

- `www/content/dsl.typ`. Its `= Fields` section documents task-file fields, not a field's `type`.
- The `$ref` cycle and missing-file refusals. `carry-a-ref-in-a-field-type` settled them.

== Dogfood

This repo's docs site is the adopter's only reference, and `just docs check` reads every page.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[every claim the page makes about the type language holds].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
