#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Source an enum from a dictionary",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 3,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
  links: depends-on("let-a-dictionary-item-hold-properties.typ"),
)

== AS-IS

An enum expands a dictionary's values and forgets the dictionary, so a field cannot read an item's properties.

+ 🔴 `crates/mindtape/src/config/tasks.rs` `expand_dict_refs` replaces each `@<dict>` entry with the dictionary's values.
+ 🔴 `crates/mindtape/src/config/value_type/shape.rs` `Constraints` holds the expanded `enum`, not the dictionary name.
+ 🔴 A field's `type.enum` has no way to say "these values come from `actors`".
+ 🔴 The `@<dict>` syntax collides with a view's `@name` in a filter.

```
$ mt config show --resolved | grep -A2 'tasks.fields.x-kind'
[tasks.fields.x-kind]
type = { type = "string", enum = ["feat", "fix", "refactor"] }
```

== TO-BE

- 🟢 `enum = ["@dicts.actors"]` sources the values from the `actors` dictionary and keeps the reference.
- 🟢 The `Shape` carries the dictionary name beside the expanded values.
- 🟢 `@dicts.<name>` is the canonical syntax. `@<name>` fails with a hint to `@dicts.<name>`.
- 🟢 An unknown `@dicts.<name>` lists the known dictionaries.
- 🟢 `[tasks.tags] allowed` accepts `@dicts.<name>` too.
- 🟢 A field whose enum names a dictionary can read the item's properties in a filter.
- 🟢 `mt config show --resolved` keeps the reference on the `enum` line and prints the expanded values on a `values` line beside it.
- 🟢 A literal beside a reference stays in the expanded list, in order. Two references union their values, in order, and drop repeats.

```
[tasks.fields.x-assignee]
type = { type = "string", enum = ["@dicts.actors"] }
required = "!terminal"
```

```
$ mt config show --resolved | grep -A3 'tasks.fields.x-assignee'
[tasks.fields.x-assignee]
enum = ["@dicts.actors"]
values = ["agent", "max"]
```

== Changes

- `crates/mindtape/src/config/value_type/shape.rs`: carry the dictionary name on the enum.
- `crates/mindtape/src/config/tasks.rs`: expand `@dicts.<name>` and keep the reference.
- `crates/mindtape/src/config/field_names.rs`: refuse `@<name>` with a hint.
- `schema/config.schema.json`: regenerate.
- `www/content/config.typ`: document the syntax, and update the named-sets page in the same pass.

== Alternatives

- A `dict = "actors"` key beside `type`. Rejected: the enum already references the values, and a second key splits one declaration.
- A `dict("actors", value)` filter function. Rejected: the field already references the dictionary. The function repeats it.
- `enum = ["@dicts.actors"]`. Chosen: the enum keeps its shape, and the reference is explicit.

== Rollback

Revert the commit. `@dicts.<name>` fails with an unknown dictionary, and `@<name>` reads as before.

== Out of scope

- The item properties. A separate task adds them.
- The filter property. A separate task reads `x-assignee.roles`.
- A dictionary reference outside an enum or an allowed list.

== Dogfood

The product owner ruled that an enum may reference a dictionary, and the reference should say it is a dictionary, not a view.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a field references its vocabulary once].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
