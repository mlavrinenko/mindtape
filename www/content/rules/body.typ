#import "../../utils/page.typ": page
#import "../../utils/ui.typ": terminal
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": checked-slices, render-slices
#import "../../utils/config-ref.typ": config-keys-table, config-values-table

#let meta = (
  route: "/rules/body/",
  label: "Body rules",
  title: "Body rules",
  summary: "Hold a task's body to a shape: a Typst check, a header rule, a content rule, or a comment policy.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../../generated/config-schema.json")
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

#raw(read("../../generated/rules-lib.typ"), lang: "typ", block: true)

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
