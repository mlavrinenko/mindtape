#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Let a dictionary item hold properties",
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
)

== AS-IS

A dictionary is a set of strings, so a vocabulary with properties has no home but a core section.

+ 🔴 `crates/mindtape/src/config/dicts.rs` holds `DictSpec` with `values`, `path`, `include` and `case`, and a `Dict` is a `BTreeSet<String>`.
+ 🔴 `path` reads a text file, one entry per line, and has no record form.
+ 🔴 `include` unions the entry sets, so two dictionaries cannot merge an item's properties.
+ 🔴 `[[actors]]` is the only registry with properties, and it is a core section.

```
$ mt dicts actors
max
agent
```

== TO-BE

- 🟢 A dictionary item is a record with a `value` and properties.
- 🟢 `path` reads `.txt` (one value per line) or `.toml` (`[[items]]` records).
- 🟢 `include` deep-merges by `value`: the including dictionary's properties win, and an included property it does not set survives.
- 🟢 Property types are string, number, boolean and list of strings.
- 🟢 Every item in a dictionary has the same property shape. A mismatch reports the item, the property and the two types. A missing property is a mismatch too.
- 🟢 `value` stays reserved. A property called `value` fails the load.
- 🟢 `case` lowercases the value, not the properties.
- 🟢 `mt dicts <name>` prints each item's value and properties. `--json` carries `value` and `properties`.

```
[dicts.actors]
path = "actors.toml"

# actors.toml
[[items]]
value = "max"
kind = "human"
roles = ["maintainer"]

[[items]]
value = "agent"
kind = "llm"
roles = []
```

```
$ mt dicts actors
max    kind=human  roles=[maintainer]
agent  kind=llm    roles=[]
```

== Changes

- `crates/mindtape/src/config/dicts.rs`: the item record, the `.txt`/`.toml` reader, the deep merge and the shape check.
- `crates/mindtape/src/config/tasks.rs`: expand an item's `value` into an enum.
- `crates/mindtape-cli/src/cmd/dicts.rs`: print the value and properties, and carry them in `--json`.
- `schema/config.schema.json` and `schema/output/dict/`: regenerate and bump.
- `www/content/named-sets.typ`: document the item, the two path formats, the merge and the shape check.
- `www/generated/named-sets-dicts.json`: regenerate.
- `crates/mindtape/src/config/dicts_tests.rs`: cover each source and each refusal.

== Alternatives

- A separate `items-path` key. Rejected: two keys for one list, and a project would pick the wrong one.
- A JSON-only record file. Rejected: TOML is the config language, and a second format adds a parser.
- `path` reads `.txt` and `.toml`. Chosen: the extension selects the format, and a plain list stays plain.

== Rollback

Revert the commit. A `.toml` path or an item property fails the load, and a `.txt` path reads as before.

== Out of scope

- The `@dicts.<name>` enum reference. A separate task keeps the dictionary name on the field.
- A filter property. A separate task reads `x-assignee.roles`.
- A record property. A later task.
- A `.txt` dictionary included into a `.toml` dictionary. A later task.

== Dogfood

The product owner ruled that a vocabulary is a dictionary with properties, not a core registry. The actor registry becomes `[dicts.actors]`, and a role becomes a property.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares a vocabulary with properties].
+ #Helps(maintainer, to: break-rather-than-hoard)[the core registry leaves].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
