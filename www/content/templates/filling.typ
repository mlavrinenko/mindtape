#import "../../utils/page.typ": page
#import "../../utils/ui.typ": terminal
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": slice-block

#let meta = (
  route: "/templates/filling/",
  label: "Filling a template",
  title: "Filling a template",
  summary: "How `mt add` fills a template's `slot()` calls from values, a file, an editor or a hook.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

// Every transcript and block below comes from examples/api-service/, which
// `just check-examples` validates; www/generate-guides.sh captures the runs.
= See the slots

Run `mt add --template <name> --describe` to see a template's slots. You can
omit `--template` to describe the
#link(u("/templates/#choose-a-template"))[default template], as this example
does. The listing gives each slot's kind, whether it's required, the values a
`choice` slot accepts and its prompt. When the project declares `[[on.add]]`
hooks, a blank line and a `hooks` heading separate them from the slots:

#terminal("api-service-describe")

`--describe=json` prints the same for a script or an agent, with the slots
under `slots` and the project's #link(u("/hooks/add/"))[`[[on.add]]`] hooks
under `hooks`.

= Fill the slots from values

#table(
  columns: 2,
  table.header([Source], [Example]),
  [A values file, YAML or JSON], [`mt add -f values.yaml`],
  [Values on stdin], [`mt add -f -`],
  [A token], [`mt add --set x-difficulty=2`, or `mt add -- x-difficulty=2`],
  [Title words], [`mt add Log slow database queries`],
  [An environment variable], [`MINDTAPE_ADD_X_DIFFICULTY=2 mt add`],
  [The slot's `default`], [`slot("x-difficulty", kind: "int", default: 1)`],
)

A later `=` wins, and a later `+=` appends to what the earlier source set.
`mt add` reads `-f` files first, then `--set` tokens, then the tokens after
`--`. Title words, environment variables and defaults fill only the slots still
empty. A slot reads the variable its `env`
names, or else `MINDTAPE_ADD_` plus its name in capitals, with `-` turned into
`_`.

A token takes three forms:

#table(
  columns: 2,
  table.header([Token], [Effect]),
  [`key=value`], [Sets the slot.],
  [`key+=value`], [Appends to a `list` slot. Repeat it for more items.],
  [`key@path`], [Reads the value from a file, dropping its trailing newlines.],
)

The first `=` or `@` in a token ends the slot name, so `title=a@b` sets the
title `a@b`. A list slot takes one value as a one-item list, so `tags=bug`
files that single tag. A title word that starts with `+`, as in
`mt add Fix login +auth`, goes to the `tags` slot if the template has one. If
you name neither a slot nor a field `mt set` writes, `mt add` refuses and
points at `mt set --help`.

A token may also set a field the template has no slot for.
`mt add --set x-due=2026-12-01` inserts `x-due` in the filed task, and
`--set tags+=bug` appends to the tags the template already writes, or to a
`tags` slot's `default`, or inserts the list when the template writes none.
#link(u("/cli/add/"))[`mt add`] lists the fields `mt set` writes, the dotted
path into a record, and the refusals.

When the template fills a field through a whole-value slot under another name,
as in `x-kind: slot("type")` or `x-machine: slot("machine")`, a token or flag
naming the field fills that slot. The slot name and the field name count as one
field, so `mt add` refuses a direct flag plus a `--set` token for either
spelling. A positional title fills an aliased title slot the same way, and the
file stem still comes from the title.

The scalar fields also have direct flags, each an alias for `--set`.
#link(u("/cli/add/"))[`mt add`] lists them and the removed `--assignee`.

= Values from a file

For long values, use `-f`. A YAML block scalar (`|`) keeps line breaks and
doesn't need shell quoting, so a `raw` section reads the same here as in the
task. `values.yaml`:

#raw(read("../../generated/api-service-values.yaml"), lang: "yaml", block: true)

`mt add -f values.yaml --print` checks the task and prints it without
writing it:

#raw(
  read("../../generated/api-service-add-print.typ"),
  lang: "typ",
  block: true,
)

A `.json`, `.yaml` or `.yml` extension picks the parser. For stdin and any
other name, `mt add` reads JSON if the text starts with `{` or `[`, and YAML
otherwise. A later `-f` file replaces an earlier one, and `null` clears it.

= What `mt add` sets for you

- `status`: the first status in the #link(u("/statuses/"))[legend] that isn't
  terminal, with today's date. If the template sets `status`, as in
  `status: done(2026, 1, 1)`, `mt add` files the task at that status with
  today's date instead. `--status <name>` picks another.
- `id`: a new UUID when `[tasks.id] format` is `uuid-v4` or `uuid-v7`. Any
  other format makes the file name the identity.
- Required fields the template leaves out. If the config requires
  `x-difficulty`, `estimate` or an `x-<ns>` field such as `x-assignee` and the
  template doesn't set it, `mt add` adds a slot for it, and it shows up in
  `--describe` and the editor. A required declared field reads the variable
  its `[tasks.fields.<name>]` `env` names, as this repo's `x-assignee` reads
  `MINDTAPE_PRINCIPAL`. A requirement that depends only on the status reads
  the status the task lands at, and `--status done` skips the slot for a field
  with `required = "not terminal"`. A required record gets one slot per leaf.

= The destination file

`mt add` writes to the first
#link(u("/concepts/#a-task-is-a-file"))[task root] and names the file after
the title: `log-slow-database-queries.typ`. `--name <stem>` sets the name.
`--dir <path>` writes to another directory, resolved the way
#link(u("/cli/add/"))[`mt add`] resolves it. A folder under a root can pick up
#link(u("/derived-tags/"))[derived tags]. `mt` removed `--into` and `--to`, and
`--dir` names the one destination. If a file with that name exists, `--dedup`
decides: `fail`, `skip` (doesn't write a file and exits 0) or `add-suffix`
(write `<name>-2.typ`).

`[tasks.naming] stem` sets the pattern the file name comes from, such as
`stem = "{x-kind}-{slug}"`. #link(u("/cli/add/#task-file-names"))[Task file
  names] lists every macro a pattern resolves.

A project's #link(u("/hooks/add/"))[`[[on.add]]`] hooks may fill fields and
choose the destination. #link(u("/hooks/add/#what-wins"))[What wins] says which
value survives.

= Fill the slots in an editor

`mt add --edit` opens your editor on a YAML file with one entry per slot,
filled with the values you passed. In a terminal, `mt add` opens it by itself
if a required slot is still empty. `[add] interactive` sets `always` or
`never`. Without a terminal on stdin and stdout, `mt add` doesn't open an
editor, and a required slot left empty fails the add with the slot's name.

Above each entry, a comment gives the slot's prompt, kind, `choices`, `default`
and `example`. A buffer `mt add` can't use comes back in the same editor, with
the error as a `#` comment above the values. A typo then costs one correction
instead of the whole form. The editor is `[add] editor`, else `$VISUAL`, else
`$EDITOR`, else `vi` (`notepad` on Windows), and a project's `[add] editor`
runs only after #link(u("/cli/allow/"))[`mt allow`]. `[add] header` replaces
the instructions at the top of the file, and `[add] comments = false` leaves
out every scaffold comment.

= When `mt add` verifies

`mt add` checks the task against your project's rules before it writes, and a
refused add doesn't write a file. `[add] verify-when` decides whether a run
checks, as a #link(u("/conditions/"))[condition] over the ambient record:
`branch`, `tty`, `stdin-tty`, `today`, `format`, `env`, `column` and
`on_branch("glob")`. Absent, every run checks.

#slice-block(
  "templates-config",
  ("default", "verify-when"),
  (
    (
      "verify-when",
      "a person at a terminal files; a script still gets the refusal",
    ),
  ),
)

A person at a terminal files an incomplete task, and a script or an agent still
gets the refusal. The default expression reads both streams, because
#link(u("/conditions/"))[`tty` alone] would call a harness a person.
`--verify` and `--no-verify` override the expression for one call.

A run that skips the check leaves an unfilled required slot as its `slot(...)`
call, runs no `[[on.add]]` hook, and writes the file. It ends on a note naming
`mt check`, which lists what the task is missing.
