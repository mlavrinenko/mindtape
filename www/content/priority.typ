#import "../utils/page.typ": page
#import "../utils/ui.typ": exit-code, terminal
#import "../utils/site.typ": u
#import "../utils/slices.typ": checked-slices, render-slices
#import "../utils/framework-notes.typ": bands-table, framework-table, scale-span

#let meta = (
  route: "/priority/",
  label: "Priority",
  title: "Priority",
  summary: "How priority works as a number on a configured scale, set by hand or scored by a framework.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// The scale, bands and framework table come from
// www/generated/frameworks.json (www/generate-facts.sh). The two blocks are
// slices of examples/priority, which `just check-examples` validates, and
// www/generate-reference.sh runs the listing and the refused write there.
#let fw = json("../generated/frameworks.json")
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

A task's `priority` holds a number on a scale. `mt` labels each number with the
band it falls in, and sorts and filters by the number. You can set the number
by hand, such as `priority: 7`, or let a framework compute it from inputs like
impact and effort. A hand-set number takes seconds. A framework takes more
input, but it scores every task on the same scale. You can then compare their
scores.

= Scale and bands

The default scale runs from #scale-span(fw.scales.priority). Each band is a
`[[tasks.collectors]]` `display` entry:

#bands-table(fw)

`[tasks.fields.x-priority]` declares the record the score reads, and its
`required` takes a filter that selects the tasks that must carry one. Bands you
declare replace the default list. `mt config show --defaults` prints the
default values, and #link(u("/config/"))[Configuration] lists every key.

= Frameworks

A framework computes the priority from inputs you fill in on the task. This
project enables ICE:

#raw(
  render-slices(
    config,
    (("framework", "score priority with ICE, and refuse a raw number"),),
    comment: "#",
  ),
  lang: "toml",
  block: true,
)

Then a task calls the framework instead of giving a number:

#raw(
  render-slices(tasks, (("ice-call", "an ICE call"),)),
  lang: "typ",
  block: true,
)

`mt` computes the score and labels it with its band. `--sort priority` and a
filter such as `priority >= 7` read the score:

#terminal("priority-ls")

`allow-manual` decides whether `mt` still accepts a raw number while a
framework is on. It defaults to `true`. With `false`, every task must
call the framework, so `mt` refuses a raw number and exits
#exit-code("priority-strict"):

#terminal("priority-strict")

To adopt exactly this setup without writing the keys, extend the
#link(u("/packs/built-in/#the-rules-in-mindtape-ice"))[`mindtape:ice`] pack. It sets
`framework`, `allow-manual = false`, `required` and `example`, and the default
scale and bands stay.

#link(u("/templates/"))[Templates & slots] shows how `mt add` fills a
framework's inputs.

= Built-in frameworks

#framework-table(fw)

To write your own, declare `[tasks.fields.x-priority]` with its inputs, their
types and bounds, and add a `[[tasks.collectors]]` entry whose `query.formula`
scores them. The five built-in packs set theirs the same way, and you can
override any of their keys. A task calls a framework with
`framework("name", input: value, ...)`. A collector whose `display` pins one
score per entry sorts each task into a category, and each category has a fixed
score on the scale.
