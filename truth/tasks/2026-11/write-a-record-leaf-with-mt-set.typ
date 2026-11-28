#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Write a record leaf with mt set",
  kind: "feat",
  priority: ice(
    impact: 5,
    confidence: 0.7,
    ease: 3,
  ),
  difficulty: 5,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

A record leaf is a hand edit, because the writer replaces a whole argument and never a key inside one.

+ Declare `[tasks.fields.x-goals] type = { * = { effect = "string", reason = "string" } }`.
+ Run `mt set 7tw x-goals.product.readable-tasks.effect=helps`.
+ 🔴 `mt set` refuses the name: `Writable::Extra` carries the path, but `task_edit::rewrite_field` edits a named argument of `task.with(…)`, not a key inside a dict literal.
+ 🔴 The only path left is a hand edit, which skips the validation `mt set` runs before it writes.
+ 🔴 Rewriting the whole `x-goals` literal would work, but it destroys the author's layout and the prose in `helps[...]`.

== TO-BE

- 🟢 `mt set <task> x-goals.product.readable-tasks.effect=helps` rewrites that leaf in place.
- 🟢 The other leaves, their order, their line breaks and their prose stay as the author wrote them.
- 🟢 The literal comes from the leaf's declared type, as it does for a scalar field.
- 🟢 `mt set` refuses a leaf the task does not carry, naming the hand edit: adding a key to a dict is a different edit.
- 🟢 The write goes through `pre_write`, so a value the project refuses never reaches the file.

```
$ mt set 7tw x-goals.product.readable-tasks.effect=helps
set build-the-merge-driver (Build the merge-driver): x-goals.product.readable-tasks.effect: "helps"
next: mt eval build-the-merge-driver
```

== Changes

- `crates/mindtape-cli/src/task_edit.rs`: a dict-key span edit beside `rewrite_field`. It finds the `task.with(…)` argument, walks the dict literal to the key, and replaces the value's span. `typst-edit` already rewrites at known spans.
- `crates/mindtape-cli/src/cmd/set.rs`: `writable(name, config)` resolves a dotted path to its leaf, and the refusal for a missing leaf spells out the hand edit.
- `crates/mindtape/src/model/writable.rs`: `Writable::Extra` already carries the path. `render_op_in` gains the leaf's type.
- `crates/mindtape-cli/src/cmd/set_tests.rs`: the red test first, a leaf rewritten in place with the surrounding layout unchanged.
- `crates/mindtape-cli/src/cmd/add/*`: `mt add -- x-goals.product.effect=helps` follows, once the edit exists.

== Alternatives

- Rebuild the whole dict literal from the parsed value: simple, and it destroys the layout and the prose the author wrote.
- A separate `mt x set` command: a second writer beside the one `mt set` already is.
- Leave it a hand edit: the field stays the one thing `mt set` cannot reach.

== Out of scope

- Adding a key the task does not carry. That is a different edit, and it needs a placement decision.
- A list leaf's element. `+=` on a leaf is its own task.
- `mt add`'s slot for a leaf. `mt add` fills a whole field.

== Dogfood

Not applicable: this repo writes `x-goals` with `#Helps`/`#Hinders`/`#Neutral` in the task body, not with `mt set`. The first adopter is a project whose own record is a hand edit.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[the write goes through `pre_write`, so a refused leaf value never reaches the file].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the writer reads a declared type at a path instead of a Rust arm per record].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
