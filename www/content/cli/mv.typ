#import "../../utils/cli-ref.typ": cli-command, cli-page

#show: cli-page.with("mv")

A task's id is its file stem, so renaming the file renames the task. Rename it
by hand and every `links:` edge to it breaks. `mt mv` renames it and rewrites
the edges that name it in the same checked write. An ambiguous or computed
target it cannot rewrite refuses the move and hints `edit the link by hand`.
`mt check` then finds the rewritten edges intact. To change the `title:`
field, use `mt set`.

#cli-command("mv")

= Moving a task from a flip

A flip can run a command but cannot move the file, so archiving a finished task
belongs to the hook. `after = [{ dir = ".archive" }]` on an `[[on.flip]]` entry
moves the landed task into that project-root-relative folder, keeping its name,
and creates the folder when it is missing. `dir` is `after`-only, and it shares
an action with no other kind.

The folder takes the date macros `{date}`, `{date:FMT}`, `{yy}`, `{mm}` and
`{dd}`, in the `[tasks.naming] stem` grammar, and nothing else. An absolute
path, a `..` component or an unknown macro fails the config load.

The move rewrites edges the way `mt mv` does. Each inbound edge follows the
file to its new relative path, computed per referrer, and the moved task's own
outbound edges follow it too. An ambiguous or computed target that must change
refuses the move with a hint to edit the link by hand. A folder outside every
task root takes the task off the board: its inbound edges become a SWHID when
git can recover the file, and `mt` strips them otherwise. The id addresses the
bytes that leave the board, and it resolves once the commit that lands the move
is in the object database.

The first matching hook's `dir` wins, and `mt` skips a later one. Actions run in
the order written, so a `run` after a `dir` sees the new path in
`$MINDTAPE_TASK_FILE`. A destination file that already exists refuses the move,
and a task already in the destination stays where it is.
