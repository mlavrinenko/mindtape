#import "../utils/page.typ": page
#import "../utils/ui.typ": capture-line, terminal
#import "../utils/site.typ": u
#import "../utils/slot-kind-notes.typ": slot-kind-notes
#import "../utils/slices.typ": slice-block

#let slot-kinds = json("../generated/slot-kinds.json")

#let meta = (
  route: "/templates/",
  label: "Templates & slots",
  title: "Templates & slots",
  summary: "How to write a template: the fields a task starts with, and the `slot()` calls `mt add` fills.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

You can write a task file by hand, but `mt add` saves you the boilerplate. It
writes a new task from a template. Every task then starts with the same fields
and sections. A template is a `.typ` file with the same fields as a task, and
its values are `slot(...)` calls. It is in a template directory rather than a
task root. #link(u("/concepts/#which-files-count-as-tasks"))[Which files count as tasks]
says why a template is not a task source. `mt add` fills the slots, sets the
status, checks the task against your rules and writes it only if it passes. If
`mt add` refuses, it doesn't leave a file behind.
#link(u("/templates/filling/"))[Filling a template] covers the values, the
destination file and the editor.

= Choose a template <choose-a-template>

Run `mt templates` to see the available names. If neither your project nor
its packs supplies a template, `mt` offers `built-in` as the default. It has
one slot, `title`.

If a project directory or a pack supplies any templates, `mt` offers only
those files. Pass `--template <name>` to choose one. To let `mt add` run
without that flag, set `[templates] default` to an available name. The
sample backend in `examples/api-service/` makes its `task.typ` the default:

#slice-block(
  "templates-config",
  ("default", "verify-when"),
  (("default", "file with task.typ unless the caller names another form"),),
)

Without a valid default, `mt add` refuses and tells you how to choose, even
if the only template file is `task.typ`:

#terminal("template-no-default")

If you pass a name that's not available, `mt add` refuses rather than
choosing another template.

= Write a template <where-a-template-lives>

Put `.typ` templates in `.mindtape/templates/`, or set `[templates] dirs` to
use other directories. Each file's stem is its template name. A
#link(u("/packs/sources/#a-pack-in-a-directory"))[directory pack] can supply
its own templates. If a pack and your project use the same name, your
project's file wins.

Sometimes `mt add` refuses a task because of one field, and another template
would have set that field the way you wanted. In that case the error suggests
that template:
#capture-line("add-template-hint", "^hint: .*sets that field itself"). Each matching
template gets its own line.

The template in `examples/api-service/.mindtape/templates/task.typ`:

#raw(read("../generated/api-service-template.typ"), lang: "typ", block: true)

Its `as-is` slot takes one plain line, then the numbered steps. The line is not
a bullet, not a marker and not a fragment, and it ends with a period or a colon.
`mt check` refuses an `AS-IS` that opens on a step, because the point belongs
before the commands.

A slot can stand for a field value, a value inside a call such as a framework
input, or a section of the body. `slot(name, ...)` takes these optional
arguments:

#table(
  columns: 2,
  table.header([Argument], [What it does]),
  [`kind`],
  [The value's kind. #slot-kinds.kinds.map(k => [#raw(k.name) is #slot-kind-notes.at(k.name)]).join([, ], last: [ or ]).],

  [`choices`],
  [The values a `choice` or `multichoice` slot accepts, each written as the literal it is: `(1, 2, 3)` for numbers, `(true, false)` for booleans, `("a", "b")` for text, and a `YYYY-MM-DD` string for a date. A filled slot writes the matched literal. A number then stays a number. If a slot is a whole field value, as in `x-kind: slot("x-kind", example: "test")`, and has no `choices` of its own, it takes the field's allowed values: the `enum` inside `[tasks.fields.<name>]` `type`, or `allowed` from `[tasks.tags]`. A field that holds a list makes the slot a `multichoice`.],

  [`default`], [The value used when nothing fills the slot.],
  [`example`],
  [A sample value that `--describe` and the editor scaffold show, and `mt check` fills. `mt add` never files it.],

  [`required`],
  [`false` lets the slot stay empty. A slot with a `default` is never required.],

  [`prompt`], [A hint that `--describe` and the editor show.],
  [`env`], [An environment variable that fills the slot.],
)

A `text` slot escapes its value, so `#`, `*`, `_`, `[` and the other markup
characters print as typed. A `raw` slot writes its value as Typst markup,
and `mt add` refuses a value that doesn't parse as markup. Use `raw` for body
sections that hold lists and code, like the template above.

A backtick in a `text` slot can mean a code span, but `text` escaping
writes it as a literal backslash. `mt add` still writes the task, but warns and
names the slot:

#terminal("add-text-slot-span")

Only the backtick warns. A path's `_` or a plain `a < b` is literal text, and
`mt add` writes it without a warning.

The `default` and `example` of a `text` or `raw` slot can be a raw block as
well as a string, so a body section's example reads as markup, as in the
template above. Typst removes the indentation every line shares, the closing
fence's line included, and ignores the language tag.

A raw slot can hold a whole section. This repository's `ux-change` template
puts the `goals` slot under `== Goals`:

#slice-block(
  "own-template",
  ("goals-slot",),
  (("goals-slot", "the whole goal block in one raw slot"),),
  lang: "typ",
  comment: "//",
)

`required: true` matters because an optional raw slot with no default fills as
the literal `none`. `mt add` refuses a blank required slot. The author then
rates every goal, by hand in the editor or with `--set goals=...`.

= Check the templates

`mt check` checks every template `mt add` accepts, so a config change that
breaks one fails there rather than at the next `mt add`. It fills each template
as `mt add` would, with every slot set to its `example`, else its `default`.
Then it checks the result like a task: alone, against an empty backlog and an
empty working tree, under the file name `mt add` would give it. A problem the
template can fix counts, and the error reports the template file and the line
of the field:
#capture-line("check-template-stale", "^error: .*bug.typ").

A problem about the backlog or the file's place doesn't count. That covers a
`tasks.filter(...).len()` cap, a rule on `ready`, `blocked`, `path` or `dir`, a link cycle, and
a link to a task that isn't there.

With `[templates] check-defaults = true`, it also fills each template with
every slot's `default`, falling back to its `example` for a slot with no
default, so a default that falls behind its example fails too. The option is
off by default because a template may leave a goal `neutral`, and `mt add`
refuses a task that helps no goal until the caller answers one. A slot with no
default, such as `goals`, has the same value in both variants. The option
leaves it alone, and `mt check` reports a breach both variants share once.

A slot with neither an `example` nor a `default` leaves the field empty, and
`mt check` reports the slot without checking the rest of that template. When
`mt add` adds a slot for a required field, the slot's example comes from the
first of these that has it:

#table(
  columns: (auto, auto),
  table.header([Table], [Key]),
  [`[tasks.fields.<name>]`], [`examples`],
  [`[tasks.estimate]` or a declared field], [`example`],
  [the field itself], [`default`],
)

If a required field has none, nothing can fill the slot, and `mt check` names
the table that should have the key. A field whose `type` is a list takes a
list, and an estimate takes a table such as `{ days = 1 }`. A framework input
keeps the example its range gives. `mt check` reports a template that doesn't
evaluate once, with the Typst error.

A `text` slot's example can't show a code span. `mt add` escapes the
backticks, so anyone who copies the example's style files literal backslashes.
`mt check` names the slot, and you either make it `raw` or drop the backticks.

`mt check` reports breaches in `built-in` as warnings unless
`[templates] fallback-severity` is `"error"`. Any
#link(u("/config/#layers"))[config layer] can set it, including the global
`defaults.toml`. This key doesn't change how project or pack templates report
breaches.
