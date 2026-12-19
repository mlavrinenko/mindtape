#import "../../utils/cli-ref.typ": cli-command, cli-page

#show: cli-page.with("set")

`mt set` writes the core fields with an unambiguous literal: `title`,
`waits-on`, `tags` and
`start`. It writes each `x-<ns>` field the project declares in
`[tasks.fields]` too, including `x-assignee`, and `mt set --help` lists every
field your project can set. A record field takes one leaf at a time: `mt set 7tw
x-goals.product.effect=helps` rewrites that value and leaves every other leaf,
its order, its line breaks and its prose as the author wrote them. A key the
dict lacks appends at the end of the literal, and a record the task lacks
becomes a new `task.with(…)` argument. It shares the field table, the `=`/`+=`
grammar and the renderer with `mt add --set`, and a value means the same on a
filed task and a new one. `+=` appends to a list field, and `=` replaces it. A
directory is not a field: `mt set dir=…` refuses, because `mt mv` only renames
a filed task and `--dir` chooses the folder only when adding.

`mt set` evaluates the edited task before writing. If a later spread overrides
the value or the edit loses a sibling field, it leaves the file alone.

#cli-command("set")
