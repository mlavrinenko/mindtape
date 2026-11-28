#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Write an x- field with mt set",
  kind: "feat",
  priority: ice(
    impact: 7,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 28),
)

== AS-IS

An `x-` field is the one field `mt set` calls unknown, so a project's own field is a hand edit.

+ Declare `[tasks.fields.x-machine]` with `values = ["alpha", "beta"]`.
+ Run `mt set 7tw x-machine=alpha`.
+ 🔴 `mt set` says `unknown field: 'x-machine'` and points at `mt set --help`: `WRITABLE` is a fixed table of nine, and `set()` matches on the name.
+ 🔴 The only path left is a hand edit, which skips the validation `mt set` runs before it writes.
+ 🔴 The completer offers the same nine names, so a tab press cannot reach the field either.
+ 🔴 `mt set` refuses a record field and a dotted path the same way, with no hint that references the hand edit.

== TO-BE

- 🟢 `mt set <task> x-machine=alpha` writes `x-machine: "alpha"` into the `task.with(…)` call, inserting the argument when the task does not carry it.
- 🟢 The literal comes from the field's declared type: a string quoted, a number bare, a date as `on(y, m, d)`, a bool as `true`, a list as an array.
- 🟢 `+=` appends to a list field and refuses a scalar one, the same as `tags`.
- 🟢 The refusal for an unknown name lists the project's declared `x-` fields beside the core ones, and the completer offers them.
- 🟢 `mt set` refuses a record field and a dotted path with a hint referencing the hand edit, until `write-a-record-leaf-with-mt-set.typ` lands.
- 🟢 The write goes through `pre_write`, so a value the project refuses never reaches the file.

```toml
[tasks.fields.x-machine]
type = "string"
values = ["alpha", "beta"]

[tasks.fields.x-owners]
type = ["string"]
```

```
$ mt set 7tw x-machine=alpha
set build-the-merge-driver (Build the merge-driver): x-machine: "alpha"
next: mt eval build-the-merge-driver
```

```
$ mt set 7tw x-owners+=max
set build-the-merge-driver (Build the merge-driver): x-owners: ("max",)
next: mt eval build-the-merge-driver
```

== Changes

- `crates/mindtape/src/model/writable.rs`: `Writable` as `Core(&'static WritableField) | Extra(ExtraField)`, `ExtraField` carrying the path and the declared type, `WritableError.field` as a `String`, `Shape::Bool`, `Shape::List`'s payload as `ListSource::Core | ListSource::Extra`, the `Bool` and `Extra` arms in `render_op`, `current_raw` and `current_literal`, and the new `get_in`, `names_in`, `current_raw_in`, `current_literal_in`, `render_op_in` and `apply_op_in` taking the config.
- `crates/mindtape-cli/src/cmd/set.rs`: `writable(name, config)` resolving a declared `x-` name, `writable_fields()` and `long_about()` taking the config, and the refusal listing them.
- `crates/mindtape-cli/src/cli/completion/sources.rs`: the completer offering the declared `x-` names beside the core ones.
- `crates/mindtape-cli/src/diag/from_lib.rs`: the `WritableError` conversion matching the `String` field.

== Alternatives

- A `--x-machine` flag on `mt add` and `mt set`: one flag per declared field, minted at runtime, which clap cannot do.
- Write every `x-` value as a quoted string: a number would read back as text and `--sort` would order it lexicographically.
- A separate `mt x set` command: a second writer beside the one `mt set` already is.

== Out of scope

- `mt add` and the `[[on.add]]` hooks. `reach-an-x-field-from-mt-add.typ` owns them.
- A `--x-machine` flag. `--set x-machine=alpha` reaches the slot once the add leaf lands.
- Writing a field the config does not declare. `is_extra` reads any `x-` name, but a write needs a declared type to render a literal.
- Writing a record leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- `estimate`'s unit dict. It stays a hand edit, as `ELSEWHERE` says.

== Dogfood

Not applicable: this repo's only `x-` field, `x-goals`, is a dict, and a dict stays a hand edit. The first adopter is a project whose own field is currently a hand edit.

== Goals

+ #Helps(adopter, to: run-checks-at-the-write)[the write goes through `pre_write`, so a refused value never reaches the file].
+ #Helps(adopter, to: explain-itself)[the refusal lists the project's own fields beside the core ones].
+ #Helps(adopter, to: keep-the-engine-agnostic)[the writer reads a declared type instead of a Rust table entry per field].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
