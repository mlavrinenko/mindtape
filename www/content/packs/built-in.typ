#import "../../utils/page.typ": page
#import "../../utils/ui.typ": callout, terminal
#import "../../utils/site.typ": REPO, mindtape, u
#import "../../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/packs/built-in/",
  label: "Built-in packs",
  title: "Built-in packs",
  summary: "The rules and parameters of `mindtape:tasks`, `mindtape:flow`, `mindtape:ice` and the other packs `mt` ships.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

= The rules in `mindtape:tasks`

`extends = ["mindtape:tasks"]` gives you the task shape #mindtape's own
backlog uses: four sections in order, plus the ones a kind or a tag adds. The
pack declares the `x-kind` field the rules read, requires it of an open task,
and rejects a comment in a task file. The `statefulness` and `examples`
parameters, both off, gate the tag rule and the two fenced-example rules. The
tables below come from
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

#let param-table(params, notes) = table(
  columns: (auto, auto, 1fr),
  table.header([Parameter], [Default], [Meaning]),
  ..params
    .pairs()
    .map(((name, value)) => (raw(name), raw(str(value)), notes.at(name)))
    .flatten(),
)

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
a glob counts once. `cap-judgment-work-at-max-source-files` refuses an open
task of judgment work whose Changes section names more than `max-files` source
files. A milestone is exempt. `keep-work-inside-changes-plan` warns when
the working tree has changed more files than the task in progress plans.

#let budget = toml("../../generated/packs/budget.toml")

#param-table(budget.params, (
  max-files: "The most source files a judgment task may plan.",
  min-difficulty: "The lowest difficulty that counts as judgment work.",
))

#rule-table(budget.tasks.rules)

The pack also sets `[tasks.estimate] units = ["src-files"]`, which keeps a task
filed with an `estimate.src-files` valid, and a `[dicts.source]` of `**`, which
counts every file. An array replaces it, so a `[dicts.source]` of yours with
`!` globs for docs and generated files replaces the pack's `**`, as
#mindtape's own does. A parameter reaches expressions only, never the unit, so
a project that sizes in `files` overrides both rules by name.

= The rules in `mindtape:tweaks`

A tweak is a change too small to plan: `mt add -t tweak` files it done, in the
commit that makes the change. `extends = ["mindtape:tweaks"]` enforces that on
a project. `file-tweak-done` refuses a tweak that isn't terminal, and
`keep-tweak-to-one-source-file` refuses a commit that closes a tweak and
changes more than one file of the `source` path set. The pack leaves the `tweak` tag to the
project: list it in `[tasks.tags]` if that table limits the tags. It sets
`[dicts.source]` to `**`, the same as `mindtape:budget`. A project can adopt
both, and the two agree. Your own `[dicts.source]` replaces it for both.

#let tweaks = toml("../../generated/packs/tweaks.toml")

#rule-table(tweaks.tasks.rules)

#rule-table(tweaks.commits.rules)

= The rules in `mindtape:commits`

`extends = ["mindtape:commits"]` applies two rules to each commit, and both
are #link(u("/commit-rules/"))[commit rules].
`add-changelog-entry-for-product-change` asks a commit that changes a file of
the `product` path set for a `CHANGELOG.md` entry. A `Changelog: none` trailer says there's nothing to
announce, and a `fixup!`, `squash!` or `amend!` subject is exempt, since
autosquash folds it into a commit that has one.
`start-named-task-in-its-commit` refuses a commit whose `Refs:` task isn't
`wip` or terminal in the staged tree.

The pack sets `[dicts.product]` to `**`. Every file counts as product.
Replace it with your own `[dicts.product]`, such as `crates/**` and
`!**/*_tests.rs`, to say what reaches a user. A project that keeps its
changelog elsewhere overrides the rule by name.

#let commits = toml("../../generated/packs/commits.toml")

#rule-table(commits.commits.rules)

= The rules in `mindtape:dogfood`

A project that builds with its own tool can ask each task how it will use the
change itself. `extends = ["mindtape:tasks", "mindtape:dogfood"]` adds a
Dogfood section after Out of scope. It must exist once, contain something ("Not
applicable" and a reason counts) and stay under 120 words. List it after
`mindtape:tasks`, since its `allow-only-declared-sections` replaces that
pack's rule of the same name, with `Dogfood` allowed, and a test keeps the two
lists one name apart.

#let dogfood = toml("../../generated/packs/dogfood.toml")

#rule-table(dogfood.tasks.body.headers.rules)

#rule-table(dogfood.tasks.body.content.rules)

= The rules in `mindtape:flow`

`extends = ["mindtape:flow"]` gives you the six statuses of the floor, with the
moves between them. A task goes `proposed`, `accepted`, `wip`, then `done`,
`cancelled` or `failed`, and a closed task reopens into `wip`. `wip` and `done`
refuse a task whose `depends-on` target lacks a terminal status. The pack also adds the
`review-stale-task-before-starting` hook, which refuses to start a task
untouched for `days` days until `mt review` stamps it. The default is 30 days.

#let flow = toml("../../generated/packs/flow.toml")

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

`extends = ["mindtape:ice"]` scores priority with the ICE framework. It sets
`framework = "ice"`, `allow-manual = false`, `required = "!terminal"` and
`example = 3` under `[tasks.priority]`. An open task then calls `ice(...)`.
`mt` refuses a raw number. The pack sets only those keys. The default 0 to 9
scale and its three bands show through, and a `[[tasks.priority.bands]]` of
yours replaces them. See #link(u("/priority/"))[Priority] for the frameworks.
