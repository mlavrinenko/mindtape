#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Move `kind` out of the Rust core",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.8,
    ease: 3,
  ),
  difficulty: 6,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: done(2026, 12, 2),
)

== AS-IS

The Rust core hardcodes one field while every other field comes from config.

+ 🔴 `crates/mindtape/src/model/mod.rs:255` stores it in `Task.kind`, not in `Task.extras`.
+ 🔴 `crates/mindtape/src/model/fields.rs:137` gives it a `FieldDef` entry beside the configured fields.
+ 🔴 `crates/mindtape/src/config/field_names.rs:109` refuses any type but a string atom, so a project can't declare `kind` as an enum of records or a list.
+ 🔴 `crates/mindtape/src/model/writable_apply.rs:197` and `crates/mindtape/src/model/writable_render.rs:162` special-case it.

```
$ grep -n 'pub kind' crates/mindtape/src/model/mod.rs
(no output)
```

An `x-kind` field already gets everything `kind` gets: `mt add` asks for it when the config marks it required (`crates/mindtape/src/template/add_slots.rs:107`), a filter reads it (`crates/mindtape/src/model/fields.rs:358`), and a commit rule reads it through `staged(...)`.

== Environment

- `mt` built from `main` at `81fd9e76`, on Linux.
- `examples/named-sets/.mindtape/config.toml:37`, which declares `[tasks.fields.kind]`.

== TO-BE

- 🟢 `kind` lives in `Task.extras` like every `x-` field.
- 🟢 A project declares `[tasks.fields.kind]` to give it a type, and `mt add` asks for it because the config marks it required.
- 🟢 `examples/named-sets` still restricts the kinds it accepts, through the ordinary field path.
- 🟢 `mt set kind` and `mt add --set kind=` go through the ordinary field writer.
- 🟢 The core names `kind` once, in `crates/mindtape/src/model/fields.rs`, where the marker key and the config key meet.

```
$ grep -n 'pub kind' crates/mindtape/src/model/mod.rs
(no output)
```

`Task` carries no `kind` field, and `crates/mindtape/src/model/fields.rs` holds the one name the core still spells.

== Changes

- `crates/mindtape/src/model/mod.rs`: `kind` reads into `extras`.
- `crates/mindtape/src/model/fields.rs`: drop the `FieldDef` entry.
- `crates/mindtape/src/config/field_names.rs`: drop the string-only rule.
- `crates/mindtape/src/model/writable_apply.rs`: drop the special case.
- `crates/mindtape/src/model/writable_render.rs`: drop the special case.

== Rollback

Revert the commit. A task file keeps `kind:` in its marker, and the reverted reader picks the value back up. Every file on disk keeps its shape.

== Out of scope

- `crates/mindtape/src/import_map/enum_fields.rs` and `crates/mindtape/src/template/add_slots.rs`. `drop-the-kind-special-cases` takes them once this lands.
- A migration for a project that relied on `kind` being core. File it once the shape of the break shows.

== Dogfood

The product owner ruled that hardcoding a field which config could declare is a defect, and that flexibility is a core feature. `kind` is the last field the Rust core names.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the core names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
