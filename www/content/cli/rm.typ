#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("rm")

`mt rm` deletes tasks and updates the references to them. Use a stem, hash or
path to select a task. Pass a folder under a task root to remove every task
inside it. `mt rm` refuses folders outside the roots. Try
`mt rm tasks/sw1 --dry-run` to preview the plan without running hooks or
writing files.

For each file git can recover, `mt rm` mints a `swh:1:rev` id and points inbound
references at it. If git can't recover the file, `mt rm` strips those references
instead. It checks `links:` edges, including helper results, and `#link(...)`
calls in body text. If a target it needs to change is ambiguous or computed,
`mt rm` refuses the removal and hints `edit the link by hand`.

Before deleting anything, `mt rm` checks project rules against the tasks that
would remain, even if it has no references to rewrite. It evaluates each
rewritten task and refuses the removal if evaluation changes anything beyond
the references to deleted tasks, such as a link to a surviving task.

A #link(u("/hooks/#removal-hooks"))[`[[on.rm]]`] gate can also refuse the plan
while every file is still there. `mt rm` doesn't commit.

#cli-command("rm")
