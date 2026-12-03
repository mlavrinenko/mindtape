#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rename `noun` to `label`",
  x-kind: "refactor",
  priority: ice(
    impact: 3,
    confidence: 0.95,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: cancelled(
    2026,
    12,
    4,
  )[The product owner removed `label` from `[tasks.fields.*]` because it collides with `[ls.columns.<name>] label`. `noun` stays. A later task reworks the message word.],
)

== AS-IS

A field's message word is a grammar term, and a declared field has no default.

+ 🔴 `crates/mindtape/src/config/tasks.rs:209` names the key `noun`, and its default is `"value"`.
+ 🔴 `crates/mindtape/src/model/field_descriptor.rs:109` carries `noun: &'a str`, and the `assignee` and `tags` descriptors set it by hand.
+ 🔴 `crates/mindtape/src/model/field_refusal.rs:211` reads "is not an allowed {noun}".
+ 🔴 `crates/mindtape/src/template/add_slots.rs:309` prompts with the field name. A declared field prompts `x-assignee`.

```
$ mt add "Fix the login redirect"
x-assignee: ...
```

== TO-BE

- 🟢 `label` replaces `noun` in `[tasks.fields.<name>]`.
- 🟢 The default is the field name without `x-`: `x-assignee` reads `assignee`.
- 🟢 The refusal and the `mt add` slot prompt use the label.
- 🟢 `[tasks.assignee]` and `[tasks.tags]` set `assignee` and `tag`.
- 🟢 A project that wrote `noun` fails with a hint to `label`.

```
$ mt add "Fix the login redirect"
assignee: ...
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: rename the key to `label`, an `Option<String>`.
- `crates/mindtape/src/model/field_descriptor.rs`: default the label from the field name.
- `crates/mindtape/src/model/field_refusal.rs`: read the label.
- `crates/mindtape/src/template/add_slots.rs`: prompt with the label.
- `schema/config.schema.json`: regenerate.
- `www/content/config.typ`: rename the key and state the default.
- `crates/mindtape/src/config/field_names.rs` and the tests: refuse `noun` with a hint.

== Rollback

Revert the commit. `noun` comes back, and a config that wrote `label` fails with a hint to `noun`.

== Out of scope

- The `assignee` cut. A separate task moves the field to `x-assignee`.
- The dictionary feature. A separate task adds item properties.

== Dogfood

The product owner ruled that a message word is a label, not a grammar term, and that a declared field should read well without a second key.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a declared field reads well without a second key].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
