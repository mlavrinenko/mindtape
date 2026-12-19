#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("add")

`mt add` writes a task source. It refuses a destination the loader would not
read back, and doesn't leave a file behind:
#link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks].

#link(u("/templates/#choose-a-template"))[Choose a template] covers
`--template` and project defaults.

`--set` names a template slot or a field `mt set` writes. `mt add` inserts a field the
template has no slot for after fill, and `mt add --set x-due=2026-12-01` works on
any template. `--dir <path>` sets one
destination: a relative path resolves from the project root. The same command
then lands in the same place from any subdirectory. `mt add` takes an absolute
one as-is. `mt add` refuses the removed `--into` and `--to` with that hint.

`--start`
is a direct alias for `--set` on that scalar field. The removed `--difficulty`
refuses with a hint to `--set x-difficulty=<value>`, the removed `--assignee`
with a hint to `--set x-assignee=<name>`, the removed `--due` with a hint to
`--set x-due=<YYYY-MM-DD>`, and the removed `--priority` with a
hint to `--set x-priority.impact=<n>`. `mt add` runs the
project's #link(u("/hooks/add/"))[`[[on.add]]`] hooks after it collects the
values, and a hook can fill a field or choose the destination.
#link(u("/hooks/add/#what-wins"))[What wins] says which value survives.

#cli-command("add")

= Task file names

`[tasks.naming] stem` is the pattern `mt add` and `mt recur` use to name a
new task file, such as `stem = "{slug}.task-{yy}{mm}{dd}"`. If it's unset,
`mt add` names the file `{slug}` and `mt recur` names a spawned occurrence
`{slug}-{date}`.

#table(
  columns: 2,
  table.header([Macro], [Expands to]),
  [`{slug}`], [The title, slugified.],
  [`{date}`],
  [Today's date, or the occurrence's date for `mt recur`, as `YYYY-MM-DD`.],

  [`{date:FMT}`],
  [The same date in the format `FMT`, built from the tokens below. Other characters pass through, so `{date:YYYY}` expands to `2026` and `{date:%Y}` to `%Y`.],

  [`{yy}`, `{mm}`, `{dd}`], [Two-digit year, month and day.],
  [`{n}`, `{n:0N}`],
  [The occurrence number, bare or zero-padded to `N` digits.],

  [`{<field>}`],
  [The value `mt add` reads for a field your config declares, such as `{x-kind}` or `{x-team}`.],
)

A name the config doesn't declare draws a refusal that lists every name a
template may use. A list field and a record field take more than one value, and
a template can't use either.

A `{date:FMT}` format reads these tokens, longest first:

#table(
  columns: 2,
  table.header([Token], [Expands to]),
  ..json("../../generated/date-tokens.json")
    .tokens
    .map(t => (
      raw(t.token),
      [#upper(t.expands_to.first())#t.expands_to.slice(1).],
    ))
    .flatten(),
)

`[tasks.naming] dedup` decides what `mt add` does if the file already exists.
`fail` stops before writing. `skip` leaves the file alone, exits 0 and reports
the existing path. `add-suffix` appends `-2`, `-3` and so on until the name is
free. If `dedup` is unset, it's `fail` when `stem` is unset and `add-suffix`
when it's set. `mt add --dedup` overrides it for one run.
