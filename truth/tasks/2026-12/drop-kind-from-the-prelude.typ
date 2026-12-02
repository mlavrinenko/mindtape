#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Drop `kind` from the prelude",
  x-kind: "fix",
  priority: ice(
    impact: 5,
    confidence: 0.85,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 1),
)

== AS-IS

The prelude accepts `kind:` as a core argument, and a project cannot turn it off.

+ 🔴 `lib/prelude.typ` declares `kind` beside `title`, `status` and `priority`, so every task file may write it.
+ 🔴 A project that declares `x-kind` carries two spellings of one idea, and the prelude knows one of them.
+ 🔴 `crates/mindtape/src/model/mod.rs` ignores the `kind` field after `remove-kind-from-the-rust-core`. A task that writes one loses the value.

```
$ grep -n 'kind' lib/prelude.typ | head -3
```

== Environment

- `mt` built from `main` at `e336f86e`, on Linux.
- `lib/prelude.typ`, the `@local/mindtape` package every task file imports.

== TO-BE

- 🟢 The prelude doesn't know `kind`. A task file writes `x-kind:` instead.
- 🟢 `mt add` asks for `x-kind` when the config marks it required, through the ordinary field path.
- 🟢 A terminal task that still writes `kind:` loads when the project retires the name. An open task fails with a hint to write `x-kind`.
- 🟢 The 0.6.0 prelude carries the declaration and retirement rules from `refuse-an-undeclared-x-field` and `let-a-project-retire-a-field`.
- 🟢 The 0.5.0 snapshot stays readable for a task that pins it.

```
$ grep -n '^  kind: none' lib/prelude.typ
(no output)
```

== Changes

- `lib/prelude.typ`: drop the `kind` argument. Extend `_refuse-unknown-slots` and the marker builder to admit a retired non-`x-` name from the `mindtape-retired` input and carry it in `extras`. The loader then applies the open/terminal rule. Refuse every other non-`x-` key.
- `lib/typst.toml` and `crates/mindtape/src/loader/embedded.rs`: bump to 0.6.0 and keep 0.5.0 in the supported set.
- `crates/mindtape/src/loader/preludes/0.5.0/prelude.typ` and `0.6.0/prelude.typ`: the 0.5.0 snapshot moves a retired `kind` from `fields` to `extras`, and the 0.6.0 snapshot carries the same rule.
- `www/content/schema.typ`, `www/content/config.typ` and `docs/src/agents.typ`: the prelude version and the retired `kind`.
- `CHANGELOG.md` and the tests: the break, the allowlist and the new generation.

== Rollback

Revert the commit. The prelude accepts `kind:` again as a core argument, and every file on disk keeps its shape.

== Out of scope

- The Rust core. `remove-kind-from-the-rust-core` carries it.
- The backlog. `migrate-the-backlog-to-x-kind` carries it.
- The retirement mechanism. `let-a-project-retire-a-field` carries it.

== Dogfood

The product owner ruled that the prelude and the core use one field set. A closed task keeps its history through the retirement list, and an open task migrates to `x-kind`.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project declares its own fields, and the prelude names none].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
