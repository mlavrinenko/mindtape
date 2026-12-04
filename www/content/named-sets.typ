#import "../utils/page.typ": page
#import "../utils/ui.typ": capture-line, exit-code, terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/named-sets/",
  label: "Views & dictionaries",
  title: "Views & dictionaries",
  summary: "How views name a filter with its sort and columns, and dictionaries name a set of items, for rules to share.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block is a slice of examples/named-sets/.mindtape/config.toml, which
// `just check-examples` validates. www/generate-reference.sh runs the
// listings in that project and the refused write in a copy.
#let view-parts = (
  ("view-default", "the listing a bare `mt ls` shows"),
  ("view-waiting", "a filter, a sort, columns and a description"),
)
#let dict-parts = (
  ("dict-verbs", "both built-in verb lists under one name"),
  ("dict-areas", "inline values, a file of values, and the case rule"),
  ("dict-kinds", "inline values only"),
  ("dict-teams", "the values an `x-` field takes"),
  ("dict-actors", "a `.toml` file of records with properties"),
)
#let item-parts = ("dict-actors-file", "the records a `.toml` file holds")
#let use-parts = (
  ("allow-lists", "allow-lists that read a dictionary"),
  ("rule", "a rule that reads a dictionary"),
)

#let slices = checked-slices(
  json("../generated/named-sets-config.json"),
  "named-sets-config",
  (view-parts + dict-parts + (item-parts,) + use-parts).map(p => p.at(0)),
)

= Views

If you keep typing the same filter, give it a name. `[views.<name>]` names a
#link(u("/filters/"))[filter] together with a sort and a set of columns, so
you can ask for the listing by name:

#raw(
  render-slices(slices, view-parts, comment: "#"),
  lang: "toml",
  block: true,
)

Every key is optional. `filter` is a filter expression, and an empty one
matches every task. `sort` takes the same specs as `--sort`, and `columns` the
same column names as `--columns`. The #link(u("/cli/ls/"))[`mt ls` page]
lists both. `mt config show --resolved` prints the `description`.

`mt ls @name` applies the view's filter, sort and columns. Inside a larger
expression, `@name` is just the view's filter, as in
`mt ls '@waiting && x-kind == "feat"'`. If no
#link(u("/cli/ls/#conditional-rules"))[`[[ls.rules]]`] entry matches, a bare
`mt ls` shows the view named `default`, or the one `[ls] default-view`
names.

#terminal("named-sets-views")

`mt` checks every view when it loads the config. Each `filter` must parse.
Each `sort` and `columns` entry must refer to a known field or view, including a
scalar `derived.<name>`. Each `@name` must refer to a view, and no view may
reference itself through `@name`.

= Dictionaries

When rules and allow-lists share a vocabulary, keep it in one place.
`[dicts.<name>]` names a set of items that rules, filters and allow-lists
share. An item is a value, with properties when you need them:

#raw(
  render-slices(slices, dict-parts, comment: "#"),
  lang: "toml",
  block: true,
)

A dictionary takes items from three keys, and needs at least one. `values`
lists plain values inline. `path` names a file relative to the project root,
or to the pack's directory for a dictionary a
#link(u("/packs/#files-a-pack-names"))[pack] declares. The extension picks the
format. A `.txt` file holds one value per line, and `mt` trims each line and
skips blank lines and lines starting with `#`. A `.toml` file holds `[[items]]`
records:

#raw(
  render-slices(slices, (item-parts,), comment: "#"),
  lang: "toml",
  block: true,
)

A property is a string, a number, a boolean, or a list of strings. `mt` reserves
`value` for the item itself. A record with a second `value` fails the load.

`include` merges other dictionaries by value, your own or the built-ins. An item
keeps its own properties and gains each property it does not set from an
included item with the same value. `values`, `path`, and `include` all feed the
merged set.

Every item in one dictionary carries the same properties. `mt` refuses a
dictionary where an item misses a property or holds another type, and the
refusal reports the item, the property, and both types.

`case` decides how a lookup compares. `fold`, the default, ignores ASCII case
and lowercases each value. The title word `Rotate` then matches the value
`rotate`. `exact` compares bytes. A property keeps its spelling under either
case. An included dictionary's items compare under the including dictionary's
`case`.

`mt` includes two dictionaries you can use without declaring them:

- `mindtape-verbs`: the 500 most frequent English verbs, in base form.
- `mindtape-dev-verbs`: verbs software work uses that the frequency list
  leaves out, such as `refactor`, `deprecate` and `rate-limit`.

Your own dictionary names can't start with `mindtape-`, because that prefix
is for the built-ins.

`mt dicts` lists every dictionary with its item count, case and source, the
built-ins included. A dictionary that `include` feeds prints the dictionaries it
merges. `mt dicts <name>` prints each item's value and properties, one item per
line, after `mt` merges `include`, `values` and `path`. A `fold` dictionary
prints each value lowercase:

#terminal("named-sets-dicts")

= Using a dictionary

`[tasks.tags] allowed` and the `enum` inside a field's `type` accept
`@dicts.<name>` in place of an entry, and a rule reads one with
#link(u("/filters/"))[`in_dict()`]:

#raw(
  render-slices(slices, use-parts, comment: "#"),
  lang: "toml",
  block: true,
)

`mt` expands each `@dicts.<name>` when it loads the config, so validation,
`mt add` completion and the generated schema all see a plain list. The list
keeps its literal entries in order, adds each dictionary's entries in
alphabetical order, and drops repeats. A field's `type` keeps the reference it
wrote, and `mt config show --resolved` prints the expanded values on a `values`
line beside the `enum`. `mt` refuses an entry that starts with `@` but not
`@dicts.`, and names the canonical spelling as the next step, so no tag or
field value can start with `@`. `mt` refuses a tag outside the list and exits
#exit-code("named-sets-allowed"):

#terminal("named-sets-allowed")

A field whose `enum` references a dictionary reads an item's property through a
dotted filter name. #link(u("/filters/"))[The filter page] shows
`x-assignee.kind` and `has(x-assignee.roles, "maintainer")`.

When a rule refuses a task because `in_dict()` missed, the refusal says which
word the dictionary lacks and names up to three of its nearest entries, as in
#capture-line("start-titles-with-a-verb", "^hint: '"). A second hint runs
`mt dicts` on that dictionary, so you can read every entry.

`mt` checks every dictionary when it loads the config. Each must have a
source and resolve to at least one entry. Each `path` must be readable. Each
`include` and `@dicts.<name>` must refer to a dictionary. For an unknown name,
`mt` lists the known dictionaries and suggests the closest match. No dictionary
may include itself, directly or through others.
