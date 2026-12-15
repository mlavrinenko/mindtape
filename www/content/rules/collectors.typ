#import "../../utils/page.typ": page
#import "../../utils/ui.typ": terminal
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/rules/collectors/",
  label: "Collectors",
  title: "Collectors",
  summary: "Derive a field from the task body, a code pattern, a Typst function or a record, and read it from a rule.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block below comes from examples/rules/, the project
// `just check-examples` validates: each TOML block is a slice of its config,
// and each refusal is a real `mt` run against a copy of it
// (www/generate-config-runs.sh).
#let slices = checked-slices(
  json("../../generated/rules-config.json"),
  "rules-config",
  (
    "required",
    "assert",
    "dir",
    "wip-cap",
    "ast-grep",
    "ast-grep-source",
    "regex-collector",
    "formula-record",
    "formula-collector",
    "collector-display",
    "check",
    "headers",
    "content",
    "comments",
  ),
)

= Collectors

Some fields are cheaper to compute than to write twice. A
`[[tasks.collectors]]` entry reads the task and publishes the result as
`derived.<name>`. A rule, a filter, a `--sort` spec and an `mt ls` column read
it like any other field. A regex collector
reads a body section, so a size cap can read the files a task's Changes section
names instead of a separate estimate:

#raw(
  render-slices(
    slices,
    (("regex-collector", "the collector and the rule that reads it"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`query` names what to read. A regex query takes `section`, one heading name or
a heading path, and `pattern`. Each match yields its first capture group, or
the whole match when the pattern has none. `group` picks one explicitly,
counting from 0. The section's text is everything under its heading down to the
next heading of the same or a higher level, the same slice a content rule
reads. A missing section yields an empty list.

An ast-grep collector matches code structure instead. It matches Rust files
(`.rs`) through the shared query engine, publishes each matching path once, and
lets a rule bound a file count the way it bounds a Changes list:

#raw(
  render-slices(
    slices,
    (
      ("ast-grep", "the collector and the rule that reads it"),
      ("ast-grep-source", "the @source set both read"),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`language` is `rust` or its alias `rs`, and a query reads only `.rs` files.
`pattern` is an
#link("https://ast-grep.github.io/guide/pattern-syntax.html")[ast-grep pattern],
and `glob` is optional, a glob or a `@name` path set that narrows the files the
query reads. Without one, it reads every file of that language git lists. Paths
are relative to the repository root, as `changed()` reads them. A nested
project prefixes its directory, as in `sub/src/**`. A file counts once however
many matches it contains. The walk needs a git working tree. Outside one,
`mt check` reports the collector problem and names `git init` as the fix. A bad
pattern fails as a config error, and so does an unknown language, a bad glob, or
a `returns` other than `{ type = "array", items = "path" }`.

A Typst collector is the escape hatch for a structure a regex or a pattern
cannot read. It calls a project function over the task, or over the field
`field` names, such as `body` or an `x-<ns>` slot. A pack's collector resolves
`typst` from the pack's own directory, and the module must exist and export the
function when the config loads. An eval error, a `panic()` or a value that does
not match `returns` is a `Collector` violation at `derived.<name>`, so it fails
`mt check` like any other breach.

A formula collector scores a record. `field` names an `x-` record declared in
`[tasks.fields]`, and `query.formula` is a Typst expression over its keys, read
as bare names. A record of `impact`, `confidence` and `ease` becomes one number
a rule can bound:

#raw(
  render-slices(
    slices,
    (
      ("formula-record", "the record the formula reads"),
      ("formula-collector", "the collector that scores it"),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

Config load parses the expression, runs the static leaf scan and compiles it.
A syntax error, an assignment, a read of the reserved `round` leaf, or module
misuse the scan can see is one config error about the collector. That is one
error rather than one problem per task. A leaf the record lacks is runtime
data, so it is a per-task `Collector` violation at `derived.<name>`. `if`, comparisons,
arithmetic and string methods are Typst's own, and `round` names `calc.round`,
the one prelude alias. A formula cannot read a leaf named `round`, though the
record may carry that key when no formula reads it. A field access on a Typst
module such as `calc` or `datetime` reads the standard library rather than the
record. A missing record, a `field` that is not a record, and a record without
a key the formula reads each give one `Collector` violation at
`derived.<name>`. A leaf that is not a number, a boolean or text gives one too.
Each fails `mt check` like any other breach. A key the formula never reads is
not a parameter, so a record may carry a sub-record or a list beside the
numbers it scores.

`returns` is a type expression. The atoms are `boolean`, `integer`, `number`,
`string`, `path`, `date` and `date-time`, and `path` and `date` are bare-string
shorthands. A `date-time` is `{ type = "string", format = "date-time" }`, a
local timestamp `YYYY-MM-DDTHH:MM:SS`, and it has no shorthand. Inside a `type`
array, write `"string"` and set `format`, as in
`{ type = ["string", "null"], format = "path" }`. A list spells
`{ type = "array", items = "path" }`, and a record spells
`{ type = "object", properties = … }`. A regex query returns a list of `string`
or of `path`, and an ast-grep query returns a list of `path`. A task the `when`
excludes has no field at all.

`display` changes the table cell, not the value. A rule is
`{ when = "…", value = "…", color = "…" }`, the rules run in order, and the
first whose `when` matches wins. `when` is a Typst expression over `value`, the
collector's own value, and over `terminal`, the task's terminal state. `value`
arrives typed: a date or date-time is a `datetime`, a boolean a `bool`, a number an
`int` or `float`, text a `str`, and an absent value `none`. A date compares
against `datetime.today()` or a span before it as
`datetime.today() - duration(days: 7)`. A date expression needs a collector
whose `returns` is a date or a date-time, and config load refuses it anywhere
else. `value` and `color` stay literal strings.

`value` is optional. Leave it out and the cell keeps its raw text and takes the
color alone, which is how a date shows its state without a second label. The
raw value still backs a filter, a sort, `--json` and CSV. A banded score reads
as a word in `mt ls` and as a number everywhere else:

#raw(
  render-slices(
    slices,
    (("collector-display", "the score collector's display rules"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

Collectors merge by name across layers and packs, exactly as rules do, and
`disable` drops one by name. Two collectors with the same name in one source
are a config error. #link(u("/cli/config/"))[`mt config show --resolved`] lists
each one's `query` and `returns` type, and `--origin` names the layer or pack it
came from. A rule whose filter names an undeclared `derived.<name>` fails
config load, so a renamed collector cannot leave a rule with nothing to read.

`mindtape:budget` includes a `changes` collector over a task's Changes section,
and its rules read `count_paths(derived.changes, "@source")`. A project that
sizes work that way sets `[tasks.estimate] required = false`. An estimate
stays optional, and #link(u("/split-oversized-tasks/"))[Split oversized tasks]
shows the rule.
