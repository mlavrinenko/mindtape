#import "../utils/page.typ": page
#import "../utils/ui.typ": terminal
#import "../utils/site.typ": u
#import "../utils/recipes.typ": own-config, recipe-config

#let meta = (
  route: "/limit-work-in-progress/",
  label: "Limit work in progress",
  title: "Limit work in progress",
  summary: "Allow one milestone and one task in progress, and refuse to start a task before the tasks it depends on are done.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

Three tasks in progress at once leave parts of all three in the working tree,
and no commit can name just one. Starting a task while its dependency is open
means writing code against a client that doesn't exist yet.

= Config

#recipe-config("limit-work-in-progress")

= Behavior

The milestone "Harden session tokens" and one task under it are in progress,
so `mt wip` won't start a second task. It also won't start a task that waits
on an open dependency, and `mt ls blocked` tells you which one:

#terminal("limit-work-in-progress")

= Rule details

A milestone groups tasks and stays open until they're done, and it can span
sessions. It has a cap of its own. The `one-milestone` rule counts the
milestones in `wip` with `tasks.filter(t => t.status != none and t.status.name == "wip" and t.x-kind == "milestone").len()`
and fails when there's more than one. `one-task` does the same for every other
task, one with no `x-kind` included, because a missing field equals no value.
Every command that writes a task checks the rules first.
#link(u("/rules/"))[Rules] covers work-in-progress caps, and
#link(u("/filters/"))[Filter language] covers `tasks.filter(...).len()`.

A task records its milestone with a `parent` link, and `mt ls` counts a
milestone's tasks in its `children` and `progress` columns.
#link(u("/links/"))[Task links] covers the edge kinds.

`tasks.status` lists the statuses a task may have. `terminal = true` marks
`done` as the status that ends a task. `unblocked = true` on `wip` makes
`mt wip` refuse a task while a `depends-on` edge links to a task that isn't
done. On `done`, it makes `mt done` refuse a milestone with an open child.
`--force` overrides both. `mt ls blocked` and its `why` column list each
waiting task and what it waits on. #link(u("/statuses/"))[Statuses] covers
terminal and unblocked statuses.

This repo exempts `ux-change` from the cap on implementation work in #own-config.
