#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/config-ref.typ": config-keys-table, config-values-table

#let meta = (
  route: "/rules/",
  label: "Rules",
  title: "Rules",
  summary: "The checks a project adds to its tasks: required fields, assertions, and the collectors that derive a field.",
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
#link(u("/rules/body/"))[Body rules] covers the markup.

A new check on an added task is a config expression, not Rust code. Write a
`[[tasks.rules]]` assertion to check a value, or an
#link(u("/hooks/"))[`[[on.add]]`] action to set a default. A `dir`
assertion holds the folder layout a hook chooses:

#raw(
  render-slices(
    slices,
    (("dir", "a rule that holds the folder a hook chose"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

= Required fields

`required` takes `true`, `false`, or a #link(u("/filters/"))[filter
  expression]. With an expression, the expression requires the field on exactly
the tasks it matches. You can set it on `[tasks.priority]`, `[tasks.estimate]`
and each `[tasks.fields.<name>]`, including a project's `x-assignee`:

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
`severity = "warn"` to make a rule advisory instead. Write `message` as the
next step: an imperative in lower case, with no trailing period or em dash,
such as `move Environment after AS-IS`.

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

`mt check` also files each #link(u("/templates/"))[template] with its examples,
and checks each result as a task. A filled template is not a task file. A rule
that reads the whole set, or where the file lives, has no answer for it and
stays out of the report. A rule about the template's own fields still reports.
#link(u("/templates/#check-the-templates"))[Check the templates] has the rest.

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

The same rule caps a view (`when = '@stuck'`), a
#link(u("/priority/"))[priority band] or an `x-kind` value.

= Collectors

A `[[tasks.collectors]]` entry derives a field a rule then reads, from a body
section, a code pattern or a Typst function:
#link(u("/rules/collectors/"))[Collectors].
