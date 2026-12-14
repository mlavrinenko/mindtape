#import "../../utils/page.typ": page
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": checked-slices, render-slices
#import "../../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/config/extension-fields/",
  label: "Extension fields",
  title: "Extension fields",
  summary: "Declare a project's own `x-<ns>` field: its type, its allowed values, and the slot `mt add` fills.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../../generated/config-schema.json")

// The union spelling and the date field's `display` are slices of
// examples/typed-choice/, which `just check-examples` validates.
#let slices = checked-slices(
  json("../../generated/typed-choice-config.json"),
  "typed-choice-config",
  ("union", "field-display"),
)

= Extension fields

A task may write an `x-<ns>` name only when `[tasks.fields.x-<ns>]` declares
it, or `[tasks.retired] fields` lists it. An undeclared name fails the load
with `undeclared x-field: x-team; declare it in [tasks.fields.x-team]`, and
every reader refuses it too: a filter, a sort, a column and `mt set` read only
a declared field.

Declare a project's own field in `[tasks.fields.x-<ns>]` before a task writes
it. The table gives the value its type and constraints, and `mt` checks a
written value against it:

#config-keys-table(schema, "tasks.fields")

A declared field takes one string unless its `type` says otherwise. `type` is a
JSON Schema, the same one a collector's `returns` spells:
`"number"`, `{ type = "array", items = "string" }` for a list, or
`{ type = "object", properties = { effect = "string" }, required = ["effect"] }`
for a record. `mt check` refuses a value of the wrong type, and a value that
misses a constraint the schema spells, such as `minimum`, `enum` or `pattern`.
A value that takes one of two or more shapes is a union. `oneOf` or `anyOf` lists
the branches, and each branch is a schema of its own:

#raw(
  render-slices(
    slices,
    (("union", "the union spelling"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`mt` reads one branch of each kind. `field` follows the record branch,
`parse_text` follows the scalar branch, and `is_scalar` answers false. A union
with two scalar branches or two record branches fails the load, and the refusal
specifies the second branch.

A `type` may also point at another schema file. `{ "$ref" = "schemas/x-points.json" }`
reads that file, and the schema it holds sets the field's shape and its
constraints. The path resolves against the directory of the config file that
declared the field, which puts `schemas/x-points.json` beside that config. A
`$ref` inside a referenced file resolves against that file's own directory.

`enum` lists the values a field takes. For a list, write it inside `items`, as
in `items = { type = "string", enum = ["web-1", "web-2"] }`, and each element
meets it. Beside `items`, `enum` constrains the entire list, as JSON Schema
reads it: the list must equal one of the listed values. `mt add` offers a
required one as a #link(u("/templates/"))[slot]. A
#link(u("/filters/"))[filter] reads the value only while the field stays
declared.

An `enum` may read a dictionary. Write `@dicts.<name>` as an entry, and `mt`
expands it to the values of `[dicts.<name>]` at config load. `mt config show
--resolved` keeps the reference on the `enum` line and prints the expanded list
on a `values` line beside it. The view derives `values`, and the config writes
`enum`. A literal beside a reference keeps its place, and two references union
their values in order and drop repeats. `[tasks.tags] allowed` takes the same
reference. `mt` refuses a bare `@<name>` with a hint to the canonical spelling.

A record's leaf takes its rule from a schema keyword. `additionalProperties`
decides what a record does with a key it doesn't declare. Three levels answer in
turn: the field's `type` when it writes the keyword, else
`[tasks.schema] additional-properties`, else `false`. `true` opens the record to
any key, `false` closes it, and a shape gives every undeclared key that shape. A
`properties` entry overrides the shape for one key. A refusal about a leaf spells
out that leaf's path, such as `x-goals.product.effect`, and an `enum` miss offers
the nearest allowed value. A refusal about the whole value stops at the field
name.

A declared field takes `display` rules, the same ones a collector takes. The
first rule whose `when` matches wins. A rule replaces the cell text, or colors
the raw text when it has no `value`. `when` is a Typst expression over the typed
`value` and `terminal`, so a date or date-time field may compare against
`datetime.today()` or `datetime.today() - duration(days: 7)`. `value` and
`color` stay literal strings. A date that colors itself needs no second label:

#raw(
  render-slices(
    slices,
    (("field-display", "a date field that colors itself"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#link(u("/rules/collectors/"))[Collectors] has the rule grammar.

A declared field is also a column name.
#link(u("/columns/"))[`mt ls`] says how a column reads it, and how a
dotted path into a record is spelled.

`examples/own-kind/` declares its own `x-kind` field with the values
`feature` and `chore`. It shows every reader: `mt add` asks for the value, a
view filters on it, a `[[commits.rules]]` entry reads it through `staged(...)`,
and `[tasks.naming]` writes it into the file name.

= Retired fields

An `x-` name is a declaration, not a free namespace: declare it here, or
retire it. `[tasks.retired] fields` lists field names a project stopped using. A terminal
task that still writes one keeps its file as written: `mt` drops the value from
the task it builds, so a listing, an emit and a rule never see it. An open task
that writes one fails, with a hint to the `x-` spelling that replaces it, and
`mt add` refuses a template or a `--set` that writes one. The list cannot name
a core field or a field `[tasks.fields]` declares. The 0.6.0 prelude drops the
old core `kind`, so a project that keeps a terminal task filed against 0.5.0
lists `"kind"` here: the task loads and the loader drops the value, while an
open task that still writes it fails with the `x-kind` hint.
