#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/config-ref.typ": config-keys-table, config-values-table

#let meta = (
  route: "/rules/",
  label: "Rules",
  title: "Rules",
  summary: "The checks a project adds to its tasks: required fields, assertions, Typst checks, body rules and comment policy.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every block below comes from examples/rules/, the project
// `just check-examples` validates: each TOML block is a slice of its config,
// and each refusal is a real `mt` run against a copy of it
// (www/generate-config-runs.sh).
#let schema = json("../generated/config-schema.json")
#let slices = checked-slices(
  json("../generated/rules-config.json"),
  "rules-config",
  (
    "required",
    "assert",
    "wip-cap",
    "ast-grep",
    "ast-grep-source",
    "check",
    "headers",
    "content",
    "comments",
  ),
)

Rules are the checks that `mt check` and every command that writes a task file
run. They check each field against the config, such as a status against the
#link(u("/statuses/"))[status legend], plus any checks you add with the keys
on this page. Rules from an ancestor directory's defaults and from rule packs
add to your project's own, as #link(u("/config/"))[Configuration] describes.
To share one set of rules between projects, see
#link(u("/packs/"))[Packs]. To read the rules your project ends up
with, run #link(u("/cli/config/"))[`mt config show --resolved`]. Its
`[[tasks.rules]]`, `[[commits.rules]]` and `[[on.flip]]`/`[[on.rm]]` sections
hold them, each rule with its `when`, `assert`, `severity` and `message`, and a
`when` or `assert` shows every tag the rule reads.

A new check on an added task is a config expression, not Rust code. Write a
`[[tasks.rules]]` assertion to check a value, or an
#link(u("/hooks/"))[`[[on.add]]`] action to set a default. A `dir`
assertion holds the folder layout a hook chooses:

// docs:hand-typed a sketch of a rule no fixture here declares
```toml
[[tasks.rules]]
name = "fixes-live-in-their-dir"
when = 'x-kind == "fix"'
assert = 'dir == "tasks/fixes"'
```

= Required fields

`required` takes `true`, `false`, or a #link(u("/filters/"))[filter
  expression]. With an expression, the expression requires the field on exactly
the tasks it matches. You can set it on `[tasks.priority]`, `[tasks.difficulty]`,
`[tasks.estimate]` and each `[tasks.fields.<name>]`, including a project's
`x-assignee`:

#raw(
  render-slices(
    slices,
    (
      (
        "required",
        "required while open; an estimate on bugs only; a known x-assignee",
      ),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`mt` refuses a write that would leave a required field empty:

#terminal("rules-required")

`mt` parses each expression once, when it loads the config. A broken one then
gives you one error that reports the field.

= Assertions

A `[[tasks.rules]]` entry with `assert` checks every task it selects against
a filter expression. Unlike `required`, it can test a field's value:

#raw(
  render-slices(
    slices,
    (("assert", "an error on open bugs, and a warning on every task"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#config-keys-table(schema, "tasks.rules")

`severity` is `error` by default, and a breach refuses the write. Write
`severity = "warn"` to make a rule advisory instead.

An `error` breach refuses the write, and `mt` doesn't write the file:

#terminal("rules-assert")

A `warn` breach prints a warning, and the write goes ahead:

#terminal("rules-warn")

`mt check` reports the same breach at the line of the task's `task.with(…)`
call. A rule with no `name` reports by its position, `rules[0]`, so you can
always find the entry. `mt` runs each `assert` and `when` once against a
sample task when it loads the config. So a rule that references an unknown field,
#link(u("/named-sets/"))[view or dictionary] gives you one config error. You
don't get one breach per task.

`mt check` also files each #link(u("/templates/"))[template] with its
examples, and with its defaults under `[templates] check-defaults`. It checks
each result as a task. A filled template is not a task file, though, so two
kinds of rule have no answer for it. `mt` leaves out of the template report a
rule that reads the whole set, such as a `count(...)` cap. It also leaves out a
rule that reads where the file lives, through `path` or `dir`. A rule about the
template's own fields still reports, so a stale template cannot slip through.

= Work-in-progress caps

`count(...)` counts the loaded tasks a filter matches (see
#link(u("/filters/"))[Filter language]). Compare it with a number to cap how
many tasks can be in a set at once:

#raw(
  render-slices(
    slices,
    (("wip-cap", "at most one task in flight"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`when` repeats the counted filter on purpose. The comparison gives the same
answer for every task. The rule then reports a breach on every task `when`
selects: the task moving into the set, and each task already in it. The second
line below is the breach on the task already in flight, reported against the
#link(u("/statuses/"))[flip] that caused it:

#terminal("rules-wip-cap")

The capped set can be any filter. The same rule then caps a view
(`when = '@stuck'`), a #link(u("/priority/"))[priority band] or an `x-kind`
value.

= Derived fields

Some fields are cheaper to compute than to write twice. A
#link(u("/config/#derived-fields"))[collector] reads the task and publishes the
result as `derived.<name>`, and a rule reads it like any other field. A regex
collector reads a body section, so a size cap can read the files a task's
Changes section names instead of a separate estimate:

// docs:hand-typed the collector and rule shape is a sketch until examples/rules carries one
```toml
[[tasks.collectors]]
name = "changes"
when = "!terminal"
query = { section = "Changes", pattern = "(?m)^\\s*-\\s+`([^`]+)`" }
returns = { type = "array", items = "path" }

[[tasks.rules]]
name = "cap-judgment-work-at-max-source-files"
when = '!terminal && difficulty >= 3'
assert = 'count_paths(derived.changes, "@source") <= 5'
message = "split the decision from the mechanical fan-out"
severity = "error"

[dicts.source]
case = "exact"
values = ["**"]
```

An ast-grep collector matches code structure instead. It matches Rust files (`.rs`)
through the shared query engine, publishes each matching path once, and lets a
rule bound a file count the way it bounds a Changes list:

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

The query's optional `glob`, a glob or `@name` path set, narrows the files it
reads. Without one, it reads every file of that language git lists. Paths are
relative to the repository root, as `changed()` reads them. A nested project
then prefixes its directory, as in `sub/src/**`. A file query needs a git working
tree. Outside one, `mt check` reports the collector problem, and the error
reports `git init` as the fix. A file counts once however many matches it
contains. The rule then bounds a file count, not a call-site count.

A Typst collector is the escape hatch for a structure a regex or a pattern
cannot read. It calls a project function over the task, or over one field, and
the rule reads the value it returns. A failed call is a `Collector` violation
at `derived.<name>`, so it fails `mt check` like any other breach.

#link(u("/cli/config/"))[`mt config show --resolved`] lists the collectors
under `[[tasks.collectors]]`, each with its `query` and its `returns` type. A
Typst collector specifies its module and function. An ast-grep collector
specifies its language, pattern and optional glob. A rule whose filter names an
undeclared `derived.<name>` fails config load, so a renamed collector cannot
leave a rule with nothing to read.

= Typst checks

The filter language reads an `x-<ns>` field's text, number or list, but
can't look inside a dictionary. `[tasks.fields.x-<ns>]` only covers a list of
strings and a `required` rule. For anything else, write a rule with `check`
instead of `assert`. It calls a Typst function in the project, with one
field's value or the task:

#raw(
  render-slices(
    slices,
    (("check", "every open task lists its acceptance criteria"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#config-keys-table(schema, "tasks.rules.check")

The function returns an array of strings. An empty array passes. Each string
is one breach, reported like an `assert` breach at the rule's `severity`:

#raw(read("../generated/rules-lib.typ"), lang: "typ", block: true)

The value arrives as a Typst literal, and a content block in it as its plain
text. A date in a `field` value arrives as a `datetime`. Without `field`, the
function receives the same task object that `mt eval --json` prints. In that
object, a date is a `YYYY-MM-DD` string. A Typst error, a `panic()` in the
function, or a return that isn't an array of strings counts as one breach with
the message. The rest of the project still loads.

`markers` is the one reserved `field`. It reads the metadata markers the body
emits instead of a task field, and the function receives them as an array of
`(label, value)` dicts in document order. `label` is the marker's Typst label,
`none` for a marker without one, and `value` is the whole value the marker
carries, so `#metadata((marker: "example", value: 1)) <example>` arrives as
`(label: "example", value: (marker: "example", value: 1))`. A task whose body
emits none of them passes an empty array, not `none`, so the function can loop
over it without a nil guard. A date in a marker value arrives as its
`YYYY-MM-DD` text, and a warm load reads the same text back from the cache.
Every other `field` is a canonical field or an `x-<ns>` slot.

When `mt` loads the config, it checks that the module exists and exports the
function, and reports each failure as its own config error. It doesn't call
the function then, so a function that rejects some values can't fail the
config load. #link(u("/self-validating-tasks/"))[Self-validating tasks] walks
through a complete example.

= Body rules

To require every task to have, say, a Summary and acceptance criteria, check its
body. Two rule families do that. Both pick sections by a path through the
heading tree. A bare string matches a heading's text exactly, and only among
the direct children of the previous step. `{ match = "regex" }` matches
heading text with a regex, and `recursive = true` lets it match at any depth.

`[[tasks.body.headers.rules]]` checks which headings exist and in what order:

#raw(
  render-slices(
    slices,
    (("headers", "one Summary, and no heading outside a fixed set"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#config-keys-table(schema, "tasks.body.headers.rules")

`[[tasks.body.content.rules]]` checks the text under a heading: everything
down to the next heading of the same or a higher level, subsections included.

#raw(
  render-slices(
    slices,
    (
      (
        "content",
        "a non-empty Summary, a detailed repro on bugs, and a dash limit",
      ),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`assert` takes one of five forms:

- `"non-empty"`: the section has some text.
- `{ words = { min = N, max = M } }`: at least `N` and / or at most `M`
  words, where a word is any run of non-whitespace characters containing a
  letter or a digit. The table must carry `min` or `max`. `mt` refuses a
  table that carries neither. `count` picks what the count counts:
  - `all` (the default): markup, fenced code, inline code and subsection
    headings all count.
  - `prose` drops fenced code and keeps inline code as part of the
    sentence it sits in.
  - `text` drops fenced code and masks inline code, so only the text
    outside code counts.
- `{ must-match = "regex" }` and `{ must-not-match = "regex" }`: the regex runs
  against the section's source text, markup included.
- `{ density = { pattern = "regex", max = N, per = "section" } }`: no single
  unit contains more than `max` matches. `per` is `section` (the default),
  `paragraph` or `sentence`. Paragraphs split at blank lines and at each list
  item. Sentences split after a `.`, `!` or `?` followed by a space or the
  end. `mt` removes code first, fenced or inline, so a match inside a code
  sample or a backtick span never counts, and a span never splits a sentence.

#config-values-table(schema, "WordCount")

`[tasks.body.content] words = { count = "prose" }` sets the unit once for
every content rule that leaves `count` out. A rule's own `count` overrides it.
The section table carries only `count`. `mt` refuses `min` or `max` there,
because a bound stays visible on the rule that enforces it.

#config-keys-table(schema, "tasks.body.content")

`mt` refuses a write that breaks a body rule, the same as a field rule.
`mt check` reports a body violation at the heading's line, or at the
`task.with(…)` line if a required section is missing, named
`body.headers.rules.<name>` or `body.content.rules.<name>`. A content rule's
`message` takes the line, and `mt` prints the check's default text as a
`note:` below it, so you still see which paragraph or sentence broke the rule. `--json` lists them
in `notes`.

#terminal("rules-content-detail")

= Review comments

If you or a reviewer leave comments in task files, you may want them cleared
before work continues. `[tasks.comments]` sets what `mt check` does with a
comment anywhere in a task file, inside `task.with(…)` or in the body:

#raw(
  render-slices(
    slices,
    (("comments", "fail on any comment except a TODO"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

#config-values-table(schema, "CommentsPolicy")

`allow-pattern` is a regex matched against the comment's text, trimmed and
without its comment markers. `mt` lets through the comments it matches. `mt` finds
comments by parsing the file, so `//` inside a string or a raw block is never
reported. Only `mt check` applies this policy. A write command won't refuse a
task for a comment.
