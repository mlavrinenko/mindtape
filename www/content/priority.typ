#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/priority/",
  label: "Priority",
  title: "Priority",
  summary: "How a project scores a task: an `x-priority` record of inputs, and `derived.priority` from a collector formula.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// The config block is a slice of examples/priority/.mindtape/config.toml and
// the task block a slice of its tasks, which `just check-examples` validates.
// www/generate-reference.sh runs the listing and the leaf write there.
#let config = checked-slices(
  json("../generated/priority-config.json"),
  "priority-config",
  ("framework",),
)
#let tasks = checked-slices(
  json("../generated/priority.json"),
  "priority",
  ("ice-call",),
)

A task's priority comes from a collector, not from a field `mt` owns. You
declare an `x-priority` record of the inputs you want to weigh, and a
`[[tasks.collectors]]` entry whose `query.formula` scores it. `mt` prints the
score as `derived.priority`, and sorts and filters by it. A record of three
guesses takes seconds to fill in, and every task lands on the same scale. Their
scores compare.

= The record and the collector

`[tasks.fields.x-priority]` declares the record, and the collector scores it:

#raw(
  render-slices(
    config,
    (
      (
        "framework",
        "the record the score reads, and the collector that scores it",
      ),
    ),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

`query.field` names the record, and each key of the record is a bare name in
`query.formula`, a Typst expression with `round` naming `calc.round`. `returns`
bounds the score, and `display` maps it to a label and a colour, so `mt ls`
shows the band rather than the number. The record's `required` and the
collector's `when` both read `"not terminal"`, so an open task is scored and a
closed one is exempt.
#link(u("/rules/collectors/"))[Collectors] covers every key.

= The task

A task writes the record and nothing else:

#raw(
  render-slices(tasks, (("ice-call", "the record on a task"),)),
  lang: "typ",
  block: true,
)

`mt` computes the score from those three numbers and never writes it back to
the file. Change a leaf and the score follows. A template that writes none of
the leaves takes them from the record's `examples` entry, which
#link(u("/templates/"))[Templates & slots] covers.

= Read the score

`derived.priority` is a column, a sort key and a filter field:

#terminal("priority-ls")

The cell shows the band, and `--sort derived.priority:desc` orders by the raw
score behind it. A filter reads the same number.

= Write the inputs

`mt set` writes one leaf at a time:

#terminal("priority-set")

A required record fills the rest from its `examples` entry, so
`mt add --set x-priority.impact=7` writes one leaf as it files the task.

= Adopt the pack

`mindtape:ice` declares this record and this collector, so one line replaces
both blocks: `extends = ["mindtape:ice"]`. The pack sets `required`, `when`,
`returns` and `display` too, and a project that extends it gets later fixes to
each. `mindtape:rice`, `mindtape:wsjf`, `mindtape:eisenhower` and
`mindtape:moscow` declare the same pair with different inputs, and
#link(u("/packs/built-in/"))[Built-in packs] lists each one's record and
collector.

= Your own formula

Declare `[tasks.fields.x-priority]` with the inputs you want, their types and
bounds, and add a `[[tasks.collectors]]` entry whose `query.formula` scores
them. A formula reads each key of the record as a bare Typst name. A key the
record does not carry is a collector problem on every task that has one, naming
the key, rather than a task that scores zero. A collector whose `display` pins
one score per entry sorts each task into a category, and each category has a
fixed score on the scale.
