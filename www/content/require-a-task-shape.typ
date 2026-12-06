#import "../utils/page.typ": page
#import "../utils/ui.typ": exit-code, terminal
#import "../utils/site.typ": u
#import "../utils/recipes.typ": own-config, pack-excerpt, recipe-config
#import "../utils/pack-tag-notes.typ": pack-tag-notes

// Every tag a built-in pack's `when` or `assert` reads through `has_tag`, off
// `pack_tags()` in crates/mindtape/src/config/pack_registry.rs. The table
// below takes the names from here and the meanings from pack-tag-notes.typ,
// and the two must name the same set.
#let pack-tags = json("../generated/pack-tags.json").pack_tags
#let tags = pack-tags.map(entry => entry.tag)
#let missing-notes = tags.filter(tag => tag not in pack-tag-notes)
#let stray-notes = pack-tag-notes.keys().filter(tag => tag not in tags)
#let tag-problems = (
  missing-notes.map(tag => tag + " has no note")
    + stray-notes.map(tag => tag + " is not a pack tag")
)
#assert(
  tag-problems.len() == 0,
  message: "www/utils/pack-tag-notes.typ and www/generated/pack-tags.json disagree: "
    + tag-problems.join(", "),
)

#let meta = (
  route: "/require-a-task-shape/",
  label: "Require a task shape",
  title: "Require a task shape",
  summary: "Refuse a task that doesn't say where it starts, what done looks like and which files change.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

A task says "Paginate the audit log" and nothing else. Whoever picks it up has
to find the bug again, guess what done means and hunt for the files. Guess
wrong and you build the wrong thing.

= Config

#recipe-config("require-a-task-shape", after: pack-excerpt((
  "open-as-is-with-the-essence",
  "write-as-is-as-numbered-steps",
  "open-to-be-bullet-with-green",
  "name-path-in-changes",
  "start-every-changes-bullet-with-path",
  "write-changes-plan",
)))

= Behavior

`mt add` refuses a task with sections left out. Fill them in, write `AS-IS` as
one sentence instead of steps, and `mt add` refuses it again:

#terminal("require-a-task-shape")

`mt add` writes a file only after both checks pass. A missing slot exits
#exit-code("require-a-task-shape", step: 0), and a broken rule exits
#exit-code("require-a-task-shape", step: 1).

= Tags

The built-in packs read these tags. `[tasks.tags] allowed` lists them, and
`mt config show --resolved` shows the rules that read them:

#table(
  columns: (auto, 1fr),
  table.header([Tag], [What it says]),
  ..tags.map(tag => (raw(tag), pack-tag-notes.at(tag))).flatten(),
)

The `statefulness` and `examples` parameters turn the tag rule and the two
fenced examples on. Both are off in the example. A task without one of these tags still passes.

= Templates and rules

Each project template defines each section as a slot, a value that `mt add`
fills in. `mt add` refuses a fill that leaves a slot out, and the pack's rules
refuse one left empty. `mt add --describe` lists the slots, each with a prompt
and an example. #link(u("/templates/"))[Templates & slots] covers both.

`extends` adopts the `mindtape:tasks` #link(u("/packs/"))[rule pack], a
set of rules that comes with `mt`. Its rules require `AS-IS`, `TO-BE`, Changes
and Out of scope, in that order. A `fix` also has Environment, a `feat`
or a `decision` includes Alternatives, a `docs` task has Source of truth,
and a task tagged `stateful` has Rollback. `AS-IS` opens with one plain line
that carries the essence, then numbered steps, with 🔴 on the step that shows
the bug. Each `TO-BE` bullet opens with 🟢, and
each Changes bullet starts with one backticked path. Changes is never empty. A question left in `TO-BE`, Changes or Out of
scope fails, so ask it before you file, while a `?` in code passes. If you edit
a task by hand, `mt check` runs the same rules on it. #link(u("/packs/"))[Packs]
lists every rule in the pack and shows how to drop one, and
#link(u("/rules/"))[Rules] covers body rules.

This repo extends the same pack in #own-config.
