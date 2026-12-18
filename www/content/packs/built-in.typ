#import "../../utils/page.typ": page
#import "../../utils/ui.typ": callout, terminal
#import "../../utils/site.typ": REPO, mindtape, u
#import "../../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/packs/built-in/",
  label: "Built-in packs",
  title: "Built-in packs",
  summary: "The rules and parameters of `mindtape:tasks`, `mindtape:links`, `mindtape:flow`, `mindtape:ice` and the other packs `mt` ships.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

= The rules in `mindtape:tasks`

`extends = ["mindtape:tasks"]` gives you the task shape #mindtape's own
backlog uses: the sections in order, plus the ones a kind or a tag adds. The
pack declares the `x-kind` field the rules read, requires it of an open task,
and rejects a comment in a task file. The tables come from
#link(REPO + "/blob/main/crates/mindtape/src/packs/tasks.toml")[the pack file],
and each message is the text `mt check` prints. The `start-title-with-verb`
rule reads the `verbs` dictionary, which the pack builds from the two word
lists `mt` provides.

#let pack = toml("../../generated/packs/tasks.toml")

#let rule-table(rules) = table(
  columns: (auto, auto, 1fr),
  table.header([Rule], [When], [Message]),
  ..rules
    .map(r => (
      raw(r.name),
      if "when" in r { raw(r.when) } else [always],
      r.at("message", default: ""),
    ))
    .flatten(),
)

// A pack parameter's default as TOML writes it. `str()` refuses a bool, and
// both packs that carry a parameter default it to `false`.
#let toml-value(v) = if type(v) == bool {
  if v { "true" } else { "false" }
} else { str(v) }

// A TOML value as TOML writes it, strings quoted and their own quotes escaped:
// a scalar bare, an array bracketed, and a table braced. `toml-value` above
// renders the scalar-only tables, where a bare string reads better.
#let toml-inline(v) = {
  if type(v) == str {
    "\"" + v.replace("\\", "\\\\").replace("\"", "\\\"") + "\""
  } else if type(v) == bool {
    if v { "true" } else { "false" }
  } else if type(v) == array {
    "[" + v.map(toml-inline).join(", ") + "]"
  } else if type(v) == dictionary {
    "{" + v.pairs().map(((k, x)) => k + " = " + toml-inline(x)).join(", ") + "}"
  } else { str(v) }
}

#let param-table(params, notes) = table(
  columns: (auto, auto, 1fr),
  table.header([Parameter], [Default], [Meaning]),
  ..params
    .pairs()
    .map(((name, value)) => (raw(name), raw(toml-value(value)), notes.at(name)))
    .flatten(),
)

// A framework pack's tables: the record its score reads and the collector that
// scores it. Every table reads the pack file `www/generate-packs.sh` copies, so
// a pack edit reaches the page without a hand copy. A leaf's type is the
// shorthand `"boolean"` or a table with `type` and its bounds or `enum`.
#let framework-pack(name) = {
  let pack = toml("../../generated/packs/" + name + ".toml")
  let field = pack.tasks.fields.at("x-priority")
  let collector = pack.tasks.collectors.first()
  heading(level: 2)[The `x-priority` record]
  table(
    columns: (auto, auto, auto),
    table.header([Leaf], [Type], [Range]),
    ..field
      .type
      .properties
      .pairs()
      .map(((leaf, shape)) => (
        raw(leaf),
        raw(if type(shape) == str { shape } else { shape.type }),
        if type(shape) == str {
          [any]
        } else if "enum" in shape {
          shape.enum.map(raw).join([, ])
        } else if "minimum" in shape {
          [#shape.minimum to #shape.maximum]
        } else {
          [any]
        },
      ))
      .flatten(),
  )
  heading(level: 2)[The `priority` collector]
  table(
    columns: (auto, auto),
    table.header([Key], [Value]),
    ..collector
      .pairs()
      .map(((key, value)) => (raw(key), raw(toml-inline(value))))
      .flatten(),
  )
}

#param-table(pack.params, (
  statefulness: "Require every open task to name `stateful` or `stateless`.",
  examples: "Require a fenced repro in AS-IS and a fenced example in TO-BE.",
))

== Task rules

#rule-table(pack.tasks.rules)

== Section rules

#rule-table(pack.tasks.body.headers.rules)

== Content rules

#rule-table(pack.tasks.body.content.rules)

== Commit rules

These run on a commit from `mt check --commit-msg` and on a range from
`mt check --commits`. See #link(u("/commit-rules/"))[Commit rules].

#rule-table(pack.commits.rules)

= The kinds in `mindtape:links`

`extends = ["mindtape:links"]` gives the default link kinds. A project
inherits them when its config declares no `[[tasks.links.kinds]]`. Declaring
a list replaces them whole. #link(u("/links/"))[Task links] lists the kinds
and their rules.

= The rules in `mindtape:wip-caps`

`extends = ["mindtape:wip-caps"]` keeps one milestone and one other task open
at a time. Both rules are errors, so `mt` refuses a flip that would open a
second one. Each cap is a parameter, read from
#link(REPO + "/blob/main/crates/mindtape/src/packs/wip-caps.toml")[the pack file]:

#let caps = toml("../../generated/packs/wip-caps.toml")

#param-table(caps.params, (
  milestones: "How many milestones may be `wip` at once.",
  leaves: "How many tasks that aren't milestones may be `wip` at once.",
))

#rule-table(caps.tasks.rules)

= The rules in `mindtape:budget`

`extends = ["mindtape:budget"]` caps a task's size at the number of source
files its Changes section names. A `changes` collector reads the first
backticked path on every bullet, so `derived.changes` is a list of paths, and
a glob counts once. A milestone is exempt from the cap.

#let budget = toml("../../generated/packs/budget.toml")

#param-table(budget.params, (
  max-files: "The most source files a judgment task may plan.",
  min-difficulty: "The lowest `x-difficulty` that counts as judgment work.",
))

#rule-table(budget.tasks.rules)

The pack also sets `[tasks.estimate] units = ["src-files"]` and a
`[dicts.source]` of `**`. An array replaces it, so a `[dicts.source]` of yours
with `!` globs for docs and generated files replaces the pack's `**`, as
#mindtape's own does. A parameter reaches expressions only, never the unit, so
a project that sizes in `files` overrides both rules by name.

= The rules in `mindtape:tweaks`

A tweak is a change too small to plan: `mt add -t tweak` files it done, in the
commit that makes the change. `extends = ["mindtape:tweaks"]` enforces that on
a project. The pack leaves the `tweak` tag to the project: list it in
`[tasks.tags]` if that table limits the tags. It sets `[dicts.source]` to `**`,
the same as `mindtape:budget`, so a project can adopt both. Your own
`[dicts.source]` replaces it for both.

#let tweaks = toml("../../generated/packs/tweaks.toml")

#rule-table(tweaks.tasks.rules)

#rule-table(tweaks.commits.rules)

= The field in `mindtape:dates`

`extends = ["mindtape:dates"]` gives a task a due date. The pack declares the
`x-due` date field and the column that shows it. It also declares the field
the `"due"` recur anchor reads. A `display` rule colors an overdue date red
while the raw date still backs a filter and a sort.

#let dates = toml("../../generated/packs/dates.toml")

#table(
  columns: (auto, auto),
  table.header([Key], [Value]),
  raw("tasks.fields.x-due"), raw(dates.tasks.fields.at("x-due").type),
  raw("ls.columns.x-due"), raw(dates.ls.columns.at("x-due").when),
  raw("tasks.recur.due-field"), raw(dates.tasks.recur.at("due-field")),
)

The pack leaves `[ls] default-sort` alone. Add `x-due` to it to order the
default listing on the date. A `display` rule or a `[ls.columns.x-due]` key in
the project's own layer replaces the pack's.

= The rules in `mindtape:commits`

#let commits = toml("../../generated/packs/commits.toml")

`extends = ["mindtape:commits"]` applies #commits.commits.rules.len() rules to
each commit, and each is a #link(u("/commit-rules/"))[commit rule]. A
`Changelog: none` trailer says there's nothing to announce, and a `fixup!`,
`squash!` or `amend!` subject is exempt, since autosquash folds it into a
commit that has one.

The pack sets `[dicts.product]` to `**`, which counts every file as product.
Replace it with your own `[dicts.product]`, such as `crates/**` and
`!**/*_tests.rs`, to say what reaches a user. A project that keeps its
changelog elsewhere overrides the rule by name.

#rule-table(commits.commits.rules)

= The rules in `mindtape:dogfood`

A project that builds with its own tool can ask each task how it will use the
change itself. `extends = ["mindtape:tasks", "mindtape:dogfood"]` adds a
Dogfood section after Out of scope. List it after `mindtape:tasks`, since its
`allow-only-declared-sections` replaces that pack's rule of the same name, with
`Dogfood` allowed, and a test keeps the two lists one name apart.

#let dogfood = toml("../../generated/packs/dogfood.toml")

#rule-table(dogfood.tasks.body.headers.rules)

#rule-table(dogfood.tasks.body.content.rules)

= The rules in `mindtape:flow`

#let flow = toml("../../generated/packs/flow.toml")

`extends = ["mindtape:flow"]` gives you the #flow.tasks.status.len() statuses
of the floor, with the moves between them. `wip` and `done` refuse a task whose
`depends-on` target lacks a terminal status. The pack also adds the
`review-stale-task-before-starting` hook, which refuses to start a task
untouched for `days` days until `mt review` stamps it.

#param-table(flow.params, (
  days: "How many days a task may sit untouched before mt refuses to start it.",
))

#table(
  columns: (auto, auto, 1fr),
  table.header([Status], [Moves to], [Blocked by an open dependency]),
  ..flow
    .tasks
    .status
    .map(s => (
      raw(s.value),
      if "to" in s { s.to.map(raw).join([, ]) } else [nothing],
      if s.at("unblocked", default: false) [yes] else [no],
    ))
    .flatten(),
)

A `[[tasks.status]]` of yours replaces the legend whole. The hook names `wip`,
so a legend with no `wip` is a config error until you list
`review-stale-task-before-starting` in `disable`. The pack leaves a close gate to the project: it would run a tool
your project may lack. See #link(u("/hooks/"))[Hooks] for writing one.

= The rules in `mindtape:ice`

`extends = ["mindtape:ice"]` scores priority with the ICE framework. The pack
declares `x-priority`, a record of `impact`, `confidence` and `ease`, and the
`priority` collector scores it with
`round(impact * confidence * ease * 0.09)`. An open task carries the record,
and `mt ls --columns title,derived.priority` shows the band the score falls in.
The pack requires the record of every open task, so `mt` refuses a task that
carries none.

#let ice = toml("../../generated/packs/ice.toml")

== The `x-priority` record

#table(
  columns: (auto, auto, auto),
  table.header([Leaf], [Type], [Range]),
  ..ice
    .tasks
    .fields
    .at("x-priority")
    .type
    .properties
    .pairs()
    .map(((leaf, shape)) => (
      raw(leaf),
      raw(shape.type),
      if "minimum" in shape { [#shape.minimum to #shape.maximum] } else [any],
    ))
    .flatten(),
)

The field is `required = "not terminal"`, so every open task carries it. Its
`examples` entry fills the leaf slots `mt add` splices into a template that
writes none.

== The `priority` collector

#table(
  columns: (auto, auto),
  table.header([Key], [Value]),
  ..ice
    .tasks
    .collectors
    .first()
    .pairs()
    .map(((key, value)) => (raw(key), raw(toml-inline(value))))
    .flatten(),
)

The `display` entries specify the bands the score falls in. The first
match wins. The table then shows the label, and the raw score still backs a
filter and a sort.

== The `display` bands

A `[[tasks.collectors]]` entry of yours replaces the `display` entries. See
#link(u("/priority/"))[Priority] for the record and the formula behind them.

= The rules in `mindtape:rice`

`extends = ["mindtape:rice"]` scores priority with the RICE framework: `reach`
on 0..10, `impact` on 1..5, `confidence` on 0..1 and `effort` on 1..10,
normalized to 0..9. The pack declares `x-priority`, a record of those four
leaves, and the `priority` collector scores it with
`round(reach * impact * confidence / effort * 0.18)`. As `mindtape:ice` does,
it requires the record of every open task, fills the leaf slots `mt add`
splices from its `examples` entry.

#framework-pack("rice")

= The rules in `mindtape:wsjf`

`extends = ["mindtape:wsjf"]` scores priority with WSJF: `cost_of_delay` on
0..10 over `job_size` on 1..10, normalized to 0..9. The `priority` collector
scores the record with `round(cost_of_delay / job_size * 0.9)`, and the pack
carries the same `required = "not terminal"` record as `mindtape:ice`.

#framework-pack("wsjf")

= The rules in `mindtape:eisenhower`

`extends = ["mindtape:eisenhower"]` scores priority with the Eisenhower
matrix: `urgent` and `important`, two booleans. The `priority` collector
scores the quadrants 9 for do, 6 for schedule, 3 for delegate and 0 for
delete, and its `display` rules name them. The pack carries the same
`required = "not terminal"` record as `mindtape:ice`.

#framework-pack("eisenhower")

= The rules in `mindtape:moscow`

`extends = ["mindtape:moscow"]` scores priority with MoSCoW: `level`, one of
`must`, `should`, `could` and `wont`. The `priority` collector scores the
levels 9, 6, 3 and 0, and its `display` rules name them. The pack carries the
same `required = "not terminal"` record as `mindtape:ice`.

#framework-pack("moscow")
