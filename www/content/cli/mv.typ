#import "../../utils/cli-ref.typ": cli-command, cli-page

#show: cli-page.with("mv")

Use `mt mv` to rename a task by changing its file stem. To change only its
`title:`, use `mt set`. `mt mv` refuses to rename a task that links to itself.
Remove the self-link or rename the file and edit the link by hand.

Before writing, `mt mv` checks project rules with the new path in place of
the old one and the inbound links rewritten. Only the task's identity and
the inbound link targets should change. If a helper also changes a link note
or another evaluated value, `mt mv` refuses the rename.

#cli-command("mv")

= Moving a task from a flip

Use `after = [{ dir = ".archive" }]` in an `[[on.flip]]` hook to move a task
after its new status lands. `dir` keeps the file name and creates the folder
if needed. Use it only in `after` and on its own in an action.

The folder is relative to the project root. It accepts `{date}`, `{date:FMT}`,
`{yy}`, `{mm}` and `{dd}` from the `[tasks.naming] stem` grammar. An absolute
path, a `..` component or an unknown macro fails the config load.

Inside the task roots, inbound links follow the new path. Outside every root,
the task leaves the board. Its inbound links become a SWHID if git can recover
the file, or `mt` strips them. The id addresses the bytes that leave the board
and resolves once git records the commit that lands the move.

The task's own links also follow the move, including links to itself. `mt`
refuses the move if it can't rewrite an ambiguous or computed target that
must change. Edit that link by hand.

Before each move, `mt` checks project rules against the resulting task set,
with the batch's landed statuses and any earlier moves. Rules don't count a
task outside the roots, but `mt` still evaluates it at its destination. The
move also stops if evaluation changes an unintended field, such as a title
read from a relative path.

The first matching hook's `dir` wins. A `run` after it sees the new path in
`$MINDTAPE_TASK_FILE`. If a different file occupies the destination, `mt`
refuses the move. A task already there stays put.
