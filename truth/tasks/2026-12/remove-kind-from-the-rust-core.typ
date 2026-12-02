#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Remove `kind` from the Rust core",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: done(2026, 12, 2),
)

== AS-IS

One field name survives in the Rust core, and a project cannot declare a field the core doesn't know.

+ 🔴 `crates/mindtape/src/model/fields.rs:248` holds `pub const KIND: &str = "kind"`.
+ 🔴 `crates/mindtape/src/model/fields.rs:259` reads `is_extra(name) || name == KIND`, which admits one name beside the `x-<ns>` ones.
+ 🔴 `crates/mindtape/src/model/mod.rs:248` moves `kind` from the marker into `Task.extras` by hand.
+ 🔴 `crates/mindtape/src/model/canonical.rs:344` and `crates/mindtape/src/import_map/mod.rs:80` give it a canonical key.

```
$ grep -rn 'fields::KIND' --include='*.rs' crates/mindtape/src/ | grep -v test
crates/mindtape/src/import_map/mod.rs:80
crates/mindtape/src/model/canonical.rs:344
crates/mindtape/src/model/canonical.rs:371
crates/mindtape/src/model/mod.rs:248
crates/mindtape/src/model/mod.rs:249
```

== Environment

- `mt` built from `main` at `6dd0f4d8`, on Linux.
- `examples/named-sets/.mindtape/config.toml`, which declares `[tasks.fields.x-kind]`.

== TO-BE

- 🟢 The Rust core doesn't spell a field name. `fields::KIND` leaves the tree.
- 🟢 A project writes `x-kind:` and declares `[tasks.fields.x-kind]` to keep the field. The ordinary `x-` path carries it.
- 🟢 `examples/named-sets` declares `x-kind` and keeps its enum.

```
$ grep -rn 'fields::KIND' --include='*.rs' crates/mindtape/src/ | wc -l
0
```

== Changes

- `crates/mindtape/src/model/fields.rs`: drop `KIND` and the special case in `reads_extras`.
- `crates/mindtape/src/model/mod.rs`: drop the hand-written move into `extras`.
- `crates/mindtape/src/model/canonical.rs`, `crates/mindtape/src/import_map/mod.rs`, `crates/mindtape-cli/src/cmd/import/input.rs` and `crates/mindtape-cli/src/cmd/schema/registry.rs`: drop the canonical key, move a v1 record's top-level `kind` under `extras.x-kind`, and bump the `ls`, `task`, `eval` and `set-ls` schemas to 2.
- `crates/mindtape/src/config/field_names.rs` and the test fixtures: refuse a name the core doesn't know, and migrate every fixture from `kind` to `x-kind`.

== Rollback

Revert the commit. A task file keeps `kind:` in its marker, and the reverted reader picks the value back up. Every file on disk keeps its shape.

== Out of scope

- The prelude. `drop-kind-from-the-prelude` carries it.
- A project that keeps an old `kind:` in its files. `let-a-project-retire-a-field` carries the allowlist.

== Dogfood

The product owner ruled that the Rust core carries no field a project could declare, and that code purity beats backwards compatibility before 1.0.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the core names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
