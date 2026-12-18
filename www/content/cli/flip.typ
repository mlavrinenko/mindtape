#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("flip")

`mt flip <status> <refs…>` sets a status, dated today, on one or more tasks,
so you don't type the date yourself. Each status in the
#link(u("/statuses/"))[status legend], the project's list of allowed statuses,
is also a command, so `mt done x` is `mt flip done x`. The legend sets which
changes `mt flip` allows and which need a note. Only `mt flip` and its status
commands run #link(u("/hooks/"))[`[[on.flip]]` hooks].

Keep one `task.with(…)` call in a file you want `mt flip` to edit. If it
finds multiple calls, or the edited task evaluates to a different status or
date, it leaves the file alone. You can still edit the file by hand.

#cli-command("flip")
