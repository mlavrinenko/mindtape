#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read `links` as a list of records",
  x-kind: "refactor",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 11),
)

== AS-IS

A task's edges reach the language one kind at a time, never as the list the task
model holds.

```console
$ mt ls 'len(links) > 3'
error: unknown field: 'links' in filter 'len(links) > 3'
```

+ 🔴 `links` is no field, so `len(links)`, `has(links)` and `miss(links)` all fail as an unknown name.
+ 🔴 `has_link("kind")` answers one kind, so counting a task's edges or finding a task none points from takes one rule per kind.
+ 🔴 `--sort links` reads as a misspelling of a scalar field, with a hint that suggests `blocks`.

```console
$ mt ls --sort links
error: unknown sort field: 'links'
hint: did you mean blocks?
```

== TO-BE

- 🟢 `links` reads as a list of records, one per edge, each holding `task` as written, `kind`, and `note` (missing when the kind takes none).
- 🟢 `len(links)` counts the edges a task has, and `has(links)` / `miss(links)` split the set with no kind named.
- 🟢 `has(links, "kind")` refuses, because an edge is a record rather than text, and the hint names `has_link("kind")`.
- 🟢 `--sort links` says the field holds a list of edge records, which has no order.
- 🟢 `--sort tags` orders by the joined tags: a list of text joins, the rule an `x-<ns>` list already follows.
- 🟢 `mt _cli --json` hands the docs both collections, and no page states by hand whether one sorts.

```console
$ mt ls 'len(links) > 3'
SLUG#  STATUS  ASSIGNEE  TITLE                                 FILE
t98    done              Add a just orient recipe               truth/tasks/2026-11/add-a-just-orient-recipe.typ

$ mt ls 'miss(links)'
SLUG#  STATUS  ASSIGNEE  TITLE                                 FILE
0ee    done              Accept a folder path in mt rm         truth/tasks/2026-10/accept-a-folder-path-in-mt-rm.typ

$ mt ls --sort links
error: sort field 'links' is a list of edge records; it has no order
```

== Changes

- `crates/mindtape/src/model/fields.rs`: `FieldValue::Record` holds named fields, a `Collection` table reads `tags` and `links`, and `edge_record` names an edge's three.
- `crates/mindtape/src/filter/context.rs`: `field_value` reads a collection before the scalar registry.
- `crates/mindtape/src/filter/predicates.rs`: `present` reads a collection as its entries, `holds` refuses a record list, and `len` loses its `tags` special case.
- `crates/mindtape/src/sort.rs`, `crates/mindtape-cli/src/cmd/ls/mod.rs`: a text collection sorts, a record list refuses with the reason, and the sort vocabulary lists both from one table.
- `crates/mindtape-cli/src/cli/tree_json.rs`: the docs' field list carries the collections.
- `crates/mindtape/src/filter/tests.rs`, `sort_tests.rs`, `sort_compare_tests.rs`, `crates/mindtape-cli/tests/it/ls_error_format_e2e.rs`: the value, the count, the refusals and the order.
- `www/utils/filter-field-notes.typ`, `www/content/filters.typ`, `skills/mindtape/references/filters.md`, `CHANGELOG.md`: what `links` and `tags` hold, and the one sort rule.

== Alternatives

- Keep `has_link("kind")` and add `count_links()`. A second hardcoded reader repeats the collision the rename removed, and the expression language gains a word per field rather than a value per field.
- Read an edge as a dict the way a declared record reads. A link's fields don't change, and a record of three names reads the same on every edge without a declaration.
- Sort `links` by its edge count. `--sort` takes no expression, and the count would need a name of its own. `len(links)` in a filter says it without a second vocabulary.

== Out of scope

- `filter`, `map`, `all` and `any` over `links`, and `to_task` to resolve `task` into a task.
- Retiring `has_link` for `any(links, …)`.

== Dogfood

`mt ls 'miss(links)'` finds a task nothing points from in one filter, where the
same question took one `has_link` per built-in kind.

== Goals

+ #Helps(adopter, to: read-tasks-at-a-glance)[a task's edges answer as a list, and counting them doesn't need one rule per kind].
+ #Helps(guide-the-implementer, to: keep-the-engine-agnostic)[a collection of records is a value the engine reads by field, and `links` is one entry in a table beside `tags`].
+ #Helps(maintainer, to: match-docs-to-code)[the field notes, the sort paragraph and the changelog read the same table].
+ #Neutral(keep-changes-safe, run-checks-at-the-write, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, break-rather-than-hoard).
