#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Drop the `kind` special cases",
  kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.85,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

Two readers name `kind` by hand, and both already work for any configured field.

+ 🔴 `crates/mindtape/src/import_map/enum_fields.rs:13` reads `config.tasks.fields.get("kind")` and checks the value against its enum. The ordinary validator covers an enum on any field.
+ 🔴 `crates/mindtape/src/template/add_slots.rs:96` calls `slots("kind")`, though the extras filter at line 107 already asks for every configured field the config marks required.
+ 🔴 `www/content/schema.typ:48` lists `kind` among the core fields.

```
$ grep -rn '"kind"' --include='*.rs' crates/mindtape/src/ | grep -v test
crates/mindtape/src/import_map/enum_fields.rs:13
crates/mindtape/src/template/add_slots.rs:96
```

== Environment

- `mt` built from `main` at `81fd9e76`, on Linux.
- `examples/named-sets`, which declares `[tasks.fields.kind]` with an enum.

== TO-BE

- 🟢 No Rust code names `kind`.
- 🟢 `mt add` asks for `kind` because the config marks it required, through the same path as `x-team`.
- 🟢 `www/content/schema.typ` reads `kind` as a configured field.

```
$ grep -rn 'check_kind\|slots("kind")' --include='*.rs' crates/mindtape/src/ | wc -l
0
```

== Changes

- `crates/mindtape/src/import_map/enum_fields.rs`: drop `check_kind`.
- `crates/mindtape/src/template/add_slots.rs`: drop the `slots("kind")` call.
- `www/content/schema.typ`: `kind` reads as a configured field.

== Out of scope

- The model change. `move-kind-out-of-the-rust-core` carries it, and this task waits on it.

== Dogfood

The product owner ruled that hardcoding a field which config could declare is a defect. Two readers still name `kind`, and both have a general path beside them.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the core names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
