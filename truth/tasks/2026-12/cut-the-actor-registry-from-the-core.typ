#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Cut the actor registry from the core",
  x-kind: "refactor",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 2,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
  links: depends-on(
    "cut-assignee-from-the-core.typ",
    "read-a-dictionary-items-property-in-a-filter.typ",
    "check-the-resolved-config-against-the-schema.typ",
  ),
)

== AS-IS

The core carries a project vocabulary and a filter function over it.

+ 🔴 `crates/mindtape/src/config/actors.rs` holds `Actor`, `ActorKind`, `Role`, `roles_of` and `validate_actors`.
+ 🔴 `crates/mindtape/src/config/mod.rs:263` carries `actors` and `roles` on `Config`, and `:326` re-exports them.
+ 🔴 `crates/mindtape/src/config/semantic.rs:56` calls `validate_actors`. The `assignee` cut removes `[tasks.assignee]` before this task lands. The call is dead code.
+ 🔴 `crates/mindtape/src/filter/compare.rs:219` resolves the virtual `role` field from the registry.
+ 🔴 `www/content/config.typ:420` documents the registry, and `www/utils/filter-field-notes.typ:35` documents `role`.
+ 🔴 `.mindtape/config.toml:503` and `examples/rules/.mindtape/config.toml:192` declare the registry.

```
$ mt config show --resolved | grep -A2 '^\[\[actors\]\]'
[[actors]]
name = "max"
kind = "human"
```

== TO-BE

- 🟢 `[[actors]]` and `[[roles]]` are unknown config keys, refused by the config-schema check.
- 🟢 `Actor`, `ActorKind`, `Role`, `roles_of` and `validate_actors` leave the tree.
- 🟢 The `role` filter leaves the language, and a filter that names it fails with a hint to `has(x-assignee.roles, ...)`.
- 🟢 `x-assignee` reads `@dicts.actors`, and the registry leaves the tree.
- 🟢 The flagship and `examples/rules` drop the registry. The flagship's `x-assignee` keeps its `@dicts.actors` values and properties.
- 🟢 A project that needs a role-like property declares `[dicts.actors]` and reads `x-assignee.roles`.

```
$ mt ls 'role == "maintainer"'
error: unknown field: 'role'
hint: read the property through the field: has(x-assignee.roles, "maintainer")
```

== Changes

- `crates/mindtape/src/config/actors.rs` and `actors_tests.rs`: delete.
- `crates/mindtape/src/config/mod.rs`: drop the `actors` and `roles` fields and the re-exports.
- `crates/mindtape/src/config/semantic.rs`: drop the `validate_actors` call if the `assignee` cut left it.
- `crates/mindtape/src/filter/compare.rs`: drop `role_field` and the `role` branch.
- `crates/mindtape/src/filter/mod.rs`: drop `role` from the syntax docs.
- `crates/mindtape/src/filter/actors_tests.rs`: drop the `role` tests. The `assignee` tests moved with the field.
- `crates/mindtape-cli/tests/it/actors_e2e.rs`: drop the `role` cases and the registry fixture. The `assignee` cases moved with the field.
- `crates/mindtape-cli/tests/it/add_assignee_e2e.rs`, `add_config_scaffold_e2e.rs` and `check_templates_e2e.rs`: drop the registry from the fixtures.
- `schema/config.schema.json`: regenerate.
- `www/content/config.typ`: drop the Actors section and the `actors`/`roles` rows.
- `www/utils/filter-field-notes.typ` and `skills/mindtape/references/filters.md`: drop the `role` entry.
- `.mindtape/config.toml` and `examples/rules/.mindtape/config.toml`: drop the registry. Keep `[dicts.actors]`.
- `www/generated/`: regenerate.
- `CHANGELOG.md`: add an entry.

== Rollback

Revert the commit. The registry and the `role` filter come back, and every task file keeps its shape.

== Out of scope

- The dictionary-with-properties feature. It lands first. This task removes the registry it replaces.
- The `assignee` cut. It lands first. `x-assignee` reads `@dicts.actors`.
- A migration for a project that uses `role`. This task removes the filter. The dictionary tasks carry the replacement, and this task lands after them.

== Dogfood

The product owner ruled that the core carries no vocabulary a project could declare. The actor registry is a project vocabulary, and `role` is a function over it. Both go. `x-assignee` reads `@dicts.actors`, and `has(x-assignee.roles, ...)` replaces `role`.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own vocabulary, and the core names none].
+ #Helps(maintainer, to: break-rather-than-hoard)[a core concept leaves before 1.0].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
