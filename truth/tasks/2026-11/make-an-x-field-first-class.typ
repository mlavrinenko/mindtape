#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Make an x- field first-class",
  priority: ice(
    impact: 7,
    confidence: 0.8,
    ease: 4,
  ),
  difficulty: 4,
  x-kind: "milestone",
  tags: ("mt", "tooling", "gating", "stateless"),
  assignee: "agent",
  status: done(2026, 11, 29)[all eight leaves landed],
)

== AS-IS

A project declares, checks and filters an `x-<ns>` slot like a core field, and the support stops there.

+ Declare `[tasks.fields.x-machine]` with `values = ["alpha", "beta"]`, and `[tasks.fields.x-points]` with none.
+ 🔴 `mt ls --columns x-machine` refuses the name: `resolve_columns` checks it against `LS_COLUMNS`, eleven built-ins.
+ 🔴 `mt set <task> x-machine=alpha` says `unknown field: 'x-machine'`: `WRITABLE` is a fixed table of nine.
+ 🔴 `mt add ... -- x-machine=alpha` says `unknown slot or field`, and an `[[on.add]]` naming it fails config load.
+ 🔴 `x-points: 3` passes `mt check` beside a task holding `"three"`, and `--sort x-points` ties the two.
+ 🔴 `x-machine: "alpa"` says `` `alpa` is not an allowed value `` and stops, while a bad tag adds `hint: did you mean alpha?`.
+ 🔴 `x-goals.product.readable-tasks.effect` returns an empty result: `from_extra` takes the whole `HVal`.

== TO-BE

- 🟢 A project declares, types, checks, shows, writes, sorts and refuses an `x-` field like a core field. The only difference left is that Rust does not know its name.
- 🟢 `type` is the same type expression `[tasks.collectors] returns` uses, so a scalar, a list and a record are all declarable.
- 🟢 `values` works on every scalar and list type, with the literal written in the field's own type.
- 🟢 A dotted path reads a leaf of a record in a filter, a sort and a column.
- 🟢 A column's header is the shortest unambiguous suffix of its key, with the `x-` prefix dropped.
- 🟢 A pack carries a field set and the columns that show it. One `extends` line adopts the vocabulary.

```toml
# a pack, adopted with one line
[tasks.fields.x-machine]
type = "string"
values = ["alpha", "beta"]
required = "!terminal"
example = "alpha"

[tasks.fields.x-points]
type = "number"

[ls.columns.x-machine]
when = "nonempty()"
```

```
$ mt ls --columns slug#,title,x-machine
SLUG#  TITLE                        MACHINE
7tw    Build the merge-driver       alpha
222    Align sidebar dots           beta
```

== Changes

- `truth/tasks/2026-11/declare-a-type-for-an-x-field.typ`: leaf 1, the `type` key, the shared type expression, the refusal and the schema.
- `truth/tasks/2026-11/accept-values-on-every-scalar-type.typ`: leaf 2, typed `values`, `default` and `example`, and the load check.
- `truth/tasks/2026-11/read-an-x-field-by-its-declared-type.typ`: leaf 3, the reader, the dotted path and the sort.
- `truth/tasks/2026-11/accept-an-x-field-as-a-column-name.typ`: leaf 4, the column vocabulary.
- `truth/tasks/2026-11/show-an-x-field-as-an-ls-column.typ`: leaf 5, the renderer and the header.
- `truth/tasks/2026-11/write-an-x-field-with-mt-set.typ`: leaf 6, `mt set`.
- `truth/tasks/2026-11/reach-an-x-field-from-mt-add.typ`: leaf 7, `mt add` and the `[[on.add]]` hooks.
- `truth/tasks/2026-11/suggest-the-nearest-value-in-an-x-refusal.typ`: leaf 8, the refusal.

Gate order. Leaf 1 first, and the `ValueType` rename lands as its first commit. That commit is a pure refactor with no red test, so it carries `Refs: declare-a-type-for-an-x-field` rather than a task file. Leaf 2 follows leaf 1, because both edit the `Descriptor` literal and bless the schema. Leaves 3, 6 and 8 follow leaf 1 in parallel. Leaf 4 follows leaf 3, because `validate_sort_spec_with`'s signature reaches `semantic.rs`, `ls.rs` and `views.rs`, which leaf 4 edits. Leaf 7 follows leaf 6 and is its mechanical fan-out, so it carries no difficulty cap. Leaf 5 follows leaves 3 and 4, because `cell()` reads `fields::extra`, whose signature leaf 3 changes.

== Out of scope

- Moving a core field to a pack. The standard fields stay. This milestone makes the extension slot their equal, not their replacement.
- `contains()` over an `x-` field. The default haystack is `title`, `id` and `body`, and `contains_field_names` returns `Vec<&'static str>`, so a name computed at run time is its own change.
- A per-field `mt add` flag. `--set x-machine=alpha` reaches the slot once leaf 7 lands.
- A `[tasks.fields]` entry for a core field. `OWN_TABLE_FIELDS` keeps refusing it.
- An open map type. `declare-a-map-type-for-an-x-field.typ` owns it, and `x-goals` becomes a column when it lands.
- Per-leaf rules. `declare-per-leaf-rules-for-an-x-record.typ` owns them.
- Writing a record leaf. `write-a-record-leaf-with-mt-set.typ` owns it.
- A custom column label. `label-an-x-column.typ` owns it.
- A typed choice slot. `offer-a-typed-choice-slot.typ` owns it.

== Dogfood

This repo's only `x-` field, `x-goals`, is a three-level open map on 725 closed tasks. Leaf 3 makes it readable: `mt ls 'x-goals.product.readable-tasks.effect == "helps"'` and `--sort x-goals.product.readable-tasks.effect` work without declaring it. It becomes a column when the map type lands, because a column needs a declaration.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[a field's type, column and refusal become config keys, so Rust keeps only the mechanism].
+ #Helps(adopter, to: adopt-in-one-line)[a pack carries a field set and the columns that show it, and a project adopts both with one extends line].
+ #Helps(adopter, to: explain-itself)[a refused x- value names the nearest allowed one, the way a bad tag already does].
+ #Helps(adopter, to: read-tasks-at-a-glance)[a project's own field reads in the same table as status and due, not only in JSON].
+ #Neutral(guide-the-implementer, run-checks-at-the-write, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code).
