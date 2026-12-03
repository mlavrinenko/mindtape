#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a dictionary item's property in a filter",
  x-kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.85,
    ease: 4,
  ),
  difficulty: 3,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
  links: depends-on("source-an-enum-from-a-dictionary.typ"),
)

== AS-IS

A filter reads a field's value, and a dictionary item's properties are invisible.

+ 🔴 `crates/mindtape/src/model/fields.rs` `FIELDS` is a static registry, and a declared field reads only its `HVal`.
+ 🔴 `crates/mindtape/src/filter/compare.rs` compares a field's value, and a dotted name resolves only a core field's property.
+ 🔴 `role == "reviewer"` is the one property read, and it is a virtual core field over `[[actors]]`.
+ 🔴 A project cannot ask "which tasks are assigned to a maintainer" without the core registry.

```
$ mt ls 'role == "maintainer"'
# works, but only for [[actors]]
$ mt ls 'x-assignee.roles == "maintainer"'
error: unknown field: x-assignee.roles
```

== TO-BE

- 🟢 `x-assignee.roles` reads the `roles` property of the item the field names.
- 🟢 `has(x-assignee.roles, "maintainer")` checks membership, and `x-assignee.kind == "human"` compares a scalar.
- 🟢 A list property compares with `has(...)`. `x-assignee.roles == "maintainer"` is false, and the docs say so.
- 🟢 A list field reads the property of each item. `has(x-reviewers.roles, "maintainer")` is true when any item holds the role.
- 🟢 Config load checks the property name against the dictionary's shape. An unknown property lists the dictionary's known properties.
- 🟢 A field whose enum doesn't reference a dictionary refuses a property with a hint to `@dicts.<name>`.
- 🟢 The `role` virtual field leaves the language, and no `has_role` function arrives.

```
$ mt ls 'has(x-assignee.roles, "maintainer")'
$ mt ls 'x-assignee.kind == "human"'
```

== Changes

- `crates/mindtape/src/model/fields.rs`: resolve a declared field's dotted property through its dictionary.
- `crates/mindtape/src/filter/compare.rs` and `filter/predicates.rs`: read the property and refuse an unknown one.
- `crates/mindtape/src/config/tasks.rs`: expose the dictionary a field's enum names.
- `www/content/filters.typ`: document the property.
- `crates/mindtape/src/filter/tests.rs`: cover the property and the refusal.

== Alternatives

- A `has_role(field, role)` function. Rejected: it hardcodes one property, and a project may need `kind` or `team`.
- A `dict("actors", value).roles` function. Rejected: the field already references the dictionary.
- A dotted property on the field. Chosen: it reads like `status.name`, and the field carries the dictionary.

== Rollback

Revert the commit. A filter that read `x-assignee.roles` fails with an unknown field, and the `role` field stays gone.

== Out of scope

- The dictionary items. A separate task adds them.
- The `@dicts.<name>` enum reference. A separate task adds it.
- A property in a `--sort` spec or a column. A later task.

== Dogfood

The product owner ruled that a vocabulary's properties come through the field, not through a function named for one property. `role` becomes `x-assignee.roles`.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project reads its own vocabulary's properties].
+ #Helps(maintainer, to: break-rather-than-hoard)[the core `role` field leaves].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
