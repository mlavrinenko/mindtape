#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("rm")

`mt rm` deletes tasks. For each one it mints a `swh:1:rev` id when git can
recover the file, then repoints every inbound reference to that id and deletes
the file. An inbound reference is a `links:` edge, written with `edge(...)` or
a project helper, or a `#link(...)` call in body text. `mt rm` also reads the
survivors' evaluated `links`, so an edge with a computed target is not missed. A
file git cannot recover (untracked, carrying uncommitted changes, or outside
the repository) has no id to point at, and `mt rm` strips its inbound
references instead. If a reference that must change is ambiguous or computed,
`mt rm` refuses the removal and hints `edit the link by hand`. Before deleting
anything, it evaluates each rewritten task. If a helper would also drop a link
to a surviving task, it stops. It doesn't commit.

Refer to a task by stem, hash or path. Give a folder under a task root instead,
and `mt rm` retires every task inside it too, as if you had listed each file.
Try `mt rm tasks/sw1 --dry-run` to see the list first. `mt rm` refuses a folder
outside every root.

A #link(u("/hooks/#removal-hooks"))[`[[on.rm]]`] hook runs before the removal
writes anything. A gate then refuses it while every file is still there. A dry
run doesn't run a hook.

#cli-command("rm")
