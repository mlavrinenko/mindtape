#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("import")

`mt import` writes each record through the same destination guard as
#link(u("/cli/add/"))[`mt add`], and
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
defines the set it writes into.

`--dir <path>` sends the whole batch to one directory, resolved the way
#link(u("/cli/add/"))[`mt add`] resolves it. Without it, each record keeps the
folder its `file` field names. `mt import` refuses the removed `--into` and
`--to` with a hint to `--dir`.

#cli-command("import")
