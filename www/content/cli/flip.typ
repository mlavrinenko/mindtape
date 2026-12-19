#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("flip")

`mt flip <status> <refs…>` sets a status with today's date on one or more
tasks. Each status in the #link(u("/statuses/"))[status legend] has its own
command: `mt done x` is short for `mt flip done x`. The legend sets which
transitions you can make and which need a note.

Keep one `task.with(…)` call in each file you want to flip. Before writing
each task, `mt` checks project rules with the proposed status and any earlier
flips in the batch. It refuses the edit if the file doesn't evaluate to the
expected status, date and note, or if another task field changes. Check the
task helpers or edit the file by hand.

Only `mt flip` and its status commands run
#link(u("/hooks/"))[`[[on.flip]]` hooks]. An `after` hook can move the task to
an archive with #link(u("/cli/mv/#moving-a-task-from-a-flip"))[`dir`]. If `mt`
refuses the move, the file stays where it was with its new status.

#cli-command("flip")
