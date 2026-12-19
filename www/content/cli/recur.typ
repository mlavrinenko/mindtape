#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("recur")

`mt recur` is the only command that advances a `recur:` field. Read commands
such as `mt ls` never change it. #link(u("/recurring/"))[Recurring tasks]
describes the schedule format and what a new occurrence keeps.

`mt recur` writes a new occurrence through the same destination guard as
#link(u("/cli/add/"))[`mt add`], into the
#link(u("/concepts/#which-files-count-as-tasks"))[task sources] it already
lives in.

For a bounded series, keep one `every()` or `rrule()` call inside `recur:`.
`mt recur` checks the resulting dates, count and other task fields before
writing. With `--advance`, it checks the whole chain before writing any file.

#cli-command("recur")
