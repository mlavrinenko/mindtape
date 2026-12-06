#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/config-ref.typ": config-keys-table
#import "../../utils/site.typ": u
#import "../../utils/ui.typ": terminal
#import "../../utils/slices.typ": slice-block

#show: cli-page.with("ls")

`mt ls` lists your tasks. Give it a #link(u("/filters/"))[filter], a sort and
a limit, or an `@name` #link(u("/named-sets/"))[view] that sets all three. A
bare `mt ls` uses the first matching `[[ls.rules]]` entry, as
#link(u("/conditions/"))[Conditions] describes, or else the default view.
`mt ls ''` lists every task.

`mt ls` lists task sources, so a file in a template directory, under a
reserved `.mindtape` or `.git` component, or at a symlink is not in the
listing. #link(u("/concepts/#which-files-count-as-tasks"))[Which files count as
  tasks] defines the set, including what an ignore rule does to it.

`--sort` also takes a scalar `derived.<name>` a project's
#link(u("/rules/collectors/"))[collector] computes. `mt ls` refuses a
derived field that is a list or a record. `--columns` takes one too, and
#link(u("/columns/"))[Columns] says how its cell renders.

Filter, sort and columns are the three facets of a listing. An `[[ls.rules]]` entry,
a view and a command-line argument each set only the facets they name.

- A filter argument replaces the filter and keeps the sort and columns of the
  rule or view underneath.
- `--sort` replaces the sort.
- `--columns` replaces the columns.
- A bare `@view` argument replaces each facet that view sets.
- `@default` stands for the default view's facets.

The default view's facets are empty unless your project changes that view,
so `--columns @default --sort @default` gets you the built-in columns and
sort:

#terminal("ls-default")

#cli-command("ls")

= The footer

The line under a table leads with how many of the project's tasks it shows,
then says where the rows came from. A view or a narrowing `[[ls.rules]]` entry
names the filter it applied, or the view's `description` in place of it. When a
rule sets the sort, its name follows. A filter you typed reads `your filter`.
The captures on this page show each form, and `mt ls --json` says where each
facet came from. The line wraps at the terminal width, and the count stays on
the line the table ends on.

An empty listing adds a `hint:` line, naming `mt ls ''` for every task and
`mt config show --resolved` for a saved view. A task file that fails to load
gets a warning naming it, and the footer counts it last. `mt ls` still lists
the rest and exits 0, while `mt check` fails on a broken file.

= Paging

`-n` cuts the list after the sort, and `--skip` drops rows before `-n` cuts.
So `mt ls -n 20 --skip 20` is the second page of 20. A cut table says how many
rows it hid and prints the command for the next page, with your filter and
flags kept and `--skip` advanced. It also keeps how you picked the project, an
`@name` or a `-w` path, so you can paste it from any directory:

#terminal("ls-cut")

`--json` reports the same facts in `truncated`: `shown`, `total` and
`next_skip`, or `null` for a complete listing. #link(u("/schema/"))[Schema]
describes the JSON, and #link(u("/agents/"))[For AI agents] shows how to page
through it.
