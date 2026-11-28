#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Reach an x- field from mt add",
  kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A declared field stays unset when `mt add` files a task, because the command reaches only the nine writable names.

+ Declare `[tasks.fields.x-machine]` with `values = ["alpha", "beta"]`.
+ Run `mt add "Fix login" -- x-machine=alpha`.
+ 🔴 `reject_unknown_keys` refuses it as `unknown slot or field: 'x-machine'`: it builds the known names from the template's slots plus `writable::names()`.
+ 🔴 `[[on.add]]` with `field = "x-machine"` is refused at config load, by the same table.
+ 🔴 `mt add --set x-machine=alpha` fails the same way, so a template cannot fill the field either.

== TO-BE

- 🟢 `mt add "Fix login" -- x-machine=alpha` writes the field, because `reject_unknown_keys` reads the same config-aware list `mt set` does.
- 🟢 `mt add --set x-machine=alpha` and `--set x-owners+=max` reach the field, with the literal the declared type renders.
- 🟢 `[[on.add]]` with `field = "x-machine"` is accepted, so a hook can fill the field when a task is filed.
- 🟢 A template that declares `slot("x-machine", …)` keeps working: the slot wins over the field, as it does for a core field.
- 🟢 A `dir` template may expand a declared `x-` field, so `dir = "tasks/{x-machine}"` works.
- 🟢 A `task.with(…)` argument named `x-machine` is a slot-alias source, so `x-machine: slot("machine")` fills `--set machine=alpha`.
- 🟢 The refusal for an unknown key lists the project's declared `x-` fields beside the core ones.

```
$ mt add "Fix login" -- x-machine=alpha
wrote tasks/2026-11/fix-login.typ (4kq)
next: mt eval 4kq
```

== Changes

- `crates/mindtape-cli/src/cmd/add/values_ops.rs`: `reject_unknown_keys` takes the config and accepts a declared `x-` name.
- `crates/mindtape-cli/src/cmd/add/seed.rs` and `crates/mindtape-cli/src/cmd/add/interactive.rs`: pass the config to `reject_unknown_keys`.
- `crates/mindtape-cli/src/cmd/add/field_values.rs`: `touched()` reads the config-aware writable list, so a non-slot `x-` field reaches the file.
- `crates/mindtape-cli/src/cmd/add/draft.rs`: the `Writable` type the set leaf introduced, and `apply_op_in` in place of `apply_op`.
- `crates/mindtape-cli/src/cmd/add/pipeline.rs`: the `writable::get` call sites switch to the `_in` variants the set leaf added.
- `crates/mindtape-cli/src/cmd/add/hooks.rs`: `[[on.add]]` action field names validate through the config-aware list, `apply_op` becomes `apply_op_in`, and `macro_value`/`expand` read `current_raw_in` so a `dir` template's `{x-machine}` expands at write time.
- `crates/mindtape/src/config/add_hooks.rs`: the load-time `[[on.add]]` field checks (`set`, `derive.field` and `append`) read the config-aware list, so `field = "x-machine"` stops failing at config load, and `render_op` becomes `render_op_in`.
- `crates/mindtape/src/config/add_hooks_dir.rs`: `validate_dir` takes the config, and `is_add_safe` in `crates/mindtape/src/config/add_hooks.rs` takes it too, so a `dir` template may expand a declared `x-` field.

== Alternatives

- A `--x-machine` flag per declared field: clap cannot mint one at runtime.
- Accept any `x-` name: a write needs a declared type to render a literal.
- A separate `mt add --x` carrier: a second grammar beside `--set`.

== Out of scope

- `mt set`. `write-an-x-field-with-mt-set.typ` owns it.
- A `--x-machine` flag.
- A template slot for an `x-` field. `slot("x-machine", …)` already works, and the slot wins.
- `mt import`. It already reads `extras`.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is a dict, and a dict stays a hand edit. The first adopter is a project that fills its own field when it files a task.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[a hook fills a declared field and the check runs before the write lands].
+ #Helps(adopter, to: adopt-in-one-line)[a pack carries a field and a hook that fills it, and a project adopts both with one extends line].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
