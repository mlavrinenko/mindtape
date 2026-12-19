# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Rules and filters can compare a link’s read-only `path` with the resolved
  task’s `path`. The original `task` text stays intact. A missing or external
  target has no path. Task JSON stays unchanged.
- `mindtape:links` supplies the default link kinds. A project’s `kinds` list
  now replaces them, so include each default you still need, or use `[]` for
  none. Assign `role = "hierarchy"` or `role = "recurrence"` to a local kind
  to select it for progress or recurring work.

- **A task's `links:` read as a value.** `links` is a list of records, one per
  edge, each carrying `task`, `kind` and `note` (missing when the kind takes
  none). `len(links)` counts the edges a task has, so `mt ls 'len(links) > 3'`
  finds the busiest tasks, and `has(links)` / `miss(links)` split the set
  without naming a kind. A text call (`matches`, `word`, `in_dict`), a
  comparison and `has(links, "kind")` all refuse an edge list, because an edge
  is a record and not text: a kind stays `has_link("kind")`. No expression reads
  one field of an edge yet. `--sort links` refuses too, naming what the field
  holds.

- **A due date in one line: `mindtape:dates`.** The pack declares `x-due` as a
  date field with a noun, an example and the `display` rule that colors an
  overdue date red, the `x-due` column that shows it when any row carries the
  field, and `[tasks.recur] due-field = "x-due"` for the `"due"` anchor. A
  project that wants the date in its default order adds `x-due` to
  `[ls] default-sort`, and one that wants another color writes its own
  `display` rule in its own layer. `examples/api-service` adopts the pack in
  place of the field block it declared by hand.

- **A recur anchor names a field.** `[tasks.recur] due-field` picks the
  declared date field the `"due"` anchor reads and `mt recur` writes, and it
  defaults to `x-due`. The anchor's name stays `"due"`; the project owns the
  field. `mt recur` reads that field instead of the core `due`, and writes the
  next occurrence back into it, so `--skip` and `--advance` shift it too. An
  `rrule(...)` is date-anchored, so it reads the same field. `mt check` refuses
  an `anchor: "due"` or an `rrule(...)` in a project that does not declare the
  field as a date, and `mt recur` refuses to run there. A project that runs
  `mt recur` therefore declares `[tasks.fields.x-due]` with `type = "date"`,
  and its tasks write `x-due:` where they wrote `due:`. `mt init --recurrence
  rrule` scaffolds the declaration. The config schema carries the key.

- **A display rule reads the clock and the terminal flag.** A `display` rule's
  `when` reads `terminal`, the task's terminal state, and compares against
  `now()` or `ago("7 days")`, the date calls a filter reads. Those two need a
  field or a collector whose type is a date, and config load refuses them
  anywhere else under the rule's own path. `value` is optional: a rule that
  names none keeps the raw cell text and applies the color alone, so a date
  shows its state without a second label. The config schema carries `value` as
  optional, and the raw value still backs a filter, a sort, `--json` and CSV.

- **A pack per framework: RICE, WSJF, Eisenhower and MoSCoW.** `mindtape:rice`,
  `mindtape:wsjf`, `mindtape:eisenhower` and `mindtape:moscow` each carry the
  practice `mindtape:ice` ships: the `x-priority` record its score reads, the
  `priority` collector, and the `required = "!terminal"` rule that holds every
  open task to it. RICE scores `round(reach * impact * confidence / effort *
  0.18)` and WSJF `round(cost_of_delay / job_size * 0.9)`; the two categorical
  frameworks score a nested `if` — the Eisenhower quadrants 9/6/3/0 and the
  MoSCoW levels 9/6/3/0 — and their `display` rules name the quadrant or the
  level rather than the number. Each record carries an `examples` entry, so
  `mt add` fills the leaf slots it splices in a bare project, and a leaf whose
  type carries an `enum` fills a `choice` slot over its values. A project that
  needs its own engine writes a collector and a `score.typ`, with no pack at
  all. `[tasks.priority]` stays until `cut-priority-from-the-core`.

- **The ICE pack carries its own record, score and bands.** `mindtape:ice`
  declares `x-priority`, a record of `impact`, `confidence` and `ease`, and the
  `priority` collector scores it with `round(impact * confidence * ease *
  0.09)`. Its `display` rules name the bands the core floor declares — 🟢 low,
  🟡 normal, 🔴 high — so `mt ls --columns title,derived.priority` shows the
  label, and the raw score still backs a filter and a sort. `required =
  "!terminal"` makes every open task carry the record. A template that writes
  none gets one leaf slot per property, each defaulted from the field's
  `examples` entry, so `mt add` files the record without a hand edit.
  `[tasks.priority]` stays until `cut-priority-from-the-core`, so a task writes
  `x-priority` beside `priority`; the templates fill both from one slot per
  leaf, so the two agree. `mt init --priority ice-strict` installs a template
  that writes both.

- **A field example meets its type's constraints.** A `[tasks.fields.<name>]`
  `default` and `examples` entry is checked against the compiled validator
  behind the field's `type`, so a value outside `minimum`, `maximum`, `enum`,
  `pattern` or `required` fails the config load before a task reads it. A
  record example's every leaf and a list example's every element are checked,
  and the refusal spells the path:
  `tasks.fields.x-score.examples[0]: 99 is not at most 10`. The allowed values
  compare canonically, as a task's value does, so `2026-1-1` and `2026-01-01`
  are one date. `mt check` and `mt add` both refuse the config.

- **A field example holds a record.** A `[tasks.fields.<name>]` `default` and
  `examples` entry is a scalar, a list or a record, recursively, so a record
  field carries the value it holds and a list field carries a list. `mt check`
  fills the slot `mt add` splices for a required record field from its example,
  and `mt add` writes the record as the Typst source a task file writes:
  `x-priority: ("confidence": 0.9, "ease": 6, "impact": 3)`. A record's `enum`
  stays refused, because its allowed values are a list of records, a separate
  feature. The config schema's `FieldLiteral` gains an array branch and an
  object branch, each holding another literal.

- **A collector scores a record with a formula.** `query = { formula = "…",
  field = "x-priority" }` evaluates an evalexpr expression over the leaves of
  one record field, so a pack carries a score without a Typst module and
  `extends` stays one line. Each key of the record is a variable, and the
  result is checked against `returns` as a Typst query's is. An integral result
  of an integer `returns` publishes as an integer, so `--json` and CSV read `6`
  rather than `6.0`. A missing record, a leaf that is not a number, a boolean
  or text, a variable the record does not carry, and a result `returns`
  refuses are each a `Collector` violation at `derived.<name>`. A leaf the
  formula never reads is not a variable, so a record may carry a sub-record or
  a list beside the numbers it scores. An expression that does not parse or
  assigns a variable fails the config load, naming
  `tasks.collectors[<index>].query.formula`. So does a `field` that is not a
  declared `x-` record root, naming `tasks.collectors[<index>].query.field`.

- **A collector labels and colors its table cell.** `display` in
  `[[tasks.collectors]]` is a list of rules, first match wins, the same key a
  declared field carries. A rule's `when` is an expression over `value`, `value`
  replaces the cell text, and `color` colors it. The raw value still backs a
  filter, a sort, `--json` and CSV, and a missing value matches no rule. A
  malformed `when`, a name other than `value`, or a function call fails the
  config load, naming `tasks.collectors.<name>.display[<index>].when`. A dotted
  path inside a collector's record carries no rule: the collector does.

- **A derived field is a column.** `--columns derived.<name>` renders a value a
  `[[tasks.collectors]]` entry computes, and so does a view's `columns` or an
  `[[ls.rules]]` override. The cell renders by the collector's `returns` type:
  a number as digits, a date through `[ls] date-format`, a list joined, and a
  missing value blank. `--json` and CSV carry the same value, with a date left
  as its ISO text and a list joined in CSV. A record and a list of records are
  no column, as a declared record is none, and the refusal names a leaf that is
  one. `[ls.columns."derived.<name>"]` takes a `label` and
  a `when` like any other column. The unknown-column hint now lists each column
  once, where `x-assignee` used to appear twice.

- **A `field` reads a record leaf.** A Typst collector's or a `check` rule's
  `field` takes a dotted name, so `field = "x-priority.impact"` hands the
  function the leaf's value and `field = "x-priority"` still hands it the
  record. Any depth works, and a missing leaf is `none` as a missing root is.
  A collector whose root `[tasks.fields]` doesn't declare fails the config
  load naming the root.

- **A declared field labels and colors its table cell.** `display` in
  `[tasks.fields.<name>]` is a list of rules, first match wins. A rule's `when`
  is an expression over `value`, `value` replaces the cell text, and `color`
  colors it. The raw value still backs a filter, a sort, `--json` and CSV, and
  `nonempty()`/`contested()` read it. A malformed `when`, a name other than
  `value`, or a function call fails the config load. `mindtape:budget` uses it
  to label `x-difficulty` with the old junior/mid/senior/staff anchors.

- **`mt _cli --json` exports the hook environment, the pack tags and the
  reserved path components.** `hook_env` lists each `MINDTAPE_*` variable a
  hook's `run` command sees with what it carries, `pack_tags` lists every tag
  a built-in pack's `when` or `assert` reads through `has_tag` with the pack
  that reads it, and `reserved_components` lists the path components no task
  source may sit under. `/hooks/`, `/require-a-task-shape/` and `/concepts/`
  render from them, and `just docs::facts` fails when a page and its fact
  disagree.

- **A declared field fills from an environment variable.** `env` in
  `[tasks.fields.<name>]` names the variable a required field's `mt add` slot
  reads when the caller doesn't set a value, and the fill note names the table
  and the variable. An optional field has no slot, so `env` has no effect
  there.

- **A filter reads a dictionary item's property.** A declared `x-<ns>` field
  whose `enum` references `@dicts.<name>` reads one of the item's properties
  through a dotted name. `x-assignee.kind == "human"` compares a scalar, and
  `has(x-assignee.roles, "maintainer")` tests a list property. A list property
  never equals a literal, and a list field reads each item's property, so
  `has(x-reviewers.roles, "maintainer")` matches when any item holds the role.
  A property the dictionary does not carry fails the config load and lists the
  properties it has. A dotted name on a field whose `enum` references no
  dictionary fails with a hint to `enum = ["@dicts.<name>"]`.

- **An enum sources its values from a dictionary.** `enum = ["@dicts.actors"]`
  expands to the `actors` dictionary's values at config load, and the field's
  shape keeps the reference beside the expanded list. `mt config show
  --resolved` prints the reference on `enum` and the values on a `values` line.
  A literal beside a reference keeps its place, and two references union their
  values in order and drop repeats. `@<name>` is refused with a hint to
  `@dicts.<name>`, and an unknown name lists the known dictionaries.
  `[tasks.tags] allowed` takes the same reference.

- **A dictionary item holds properties.** A `[dicts.<name>]` item is now a
  value with properties, and `path` reads a `.toml` file of `[[items]]`
  records beside the `.txt` file of one value per line it already read. A
  property is a string, a number, a boolean or a list of strings. `include`
  merges items by value: the including dictionary's properties win, and an
  included property it does not set survives. Every item in one dictionary
  carries the same shape, and a mismatch reports the item, the property and
  both types. `value` is reserved, and `case` lowercases the value alone.
  `mt dicts <name>` prints each item's value and properties, and `--json`
  carries `value` and `properties` under `schema/output/dict/2.schema.json`.

- **A filter reads the date part of a timestamp.** `date(modified)` is the
  task file's mtime as `YYYY-MM-DD`, so `date(modified) == status.date`
  matches a task whose file changed on the day the status records. A literal
  works too: `date("2026-12-03T14:32:07")` is `2026-12-03`. A value that is
  neither a date nor a timestamp is an error naming `date()`.

- **A filter reads a task file's modification time.** `modified` holds the
  file's mtime as a local ISO timestamp, `YYYY-MM-DDTHH:MM:SS`, so
  `terminal && modified >= now()` is today's closes and
  `modified >= ago("1 day") && modified < now()` is yesterday's. `ago("...")`
  reads a calendar interval (`"1 month"`, `"1 year"`) as a date and a clock
  interval (`"3 hours"`) as a timestamp. `--sort modified` orders by the time.
  A warm cache hit re-stats the file, and a task read from a commit state has
  no `modified`.

- **A folder in `extends` may hold a set of packs.** A directory without
  `pack.toml` reads every `*.toml` file directly in it as one pack, sorted
  bytewise by file name in a case-sensitive order. A `pack.toml` still makes
  the folder one pack and hides the others. An empty folder refuses by name.
  A chunk folder doesn't add `templates/`, and `with` refuses it because each
  chunk sets its own `[params]` defaults.

- **A project retires a field its tasks keep.** `[tasks.retired] fields` lists
  names no open task may write. A terminal task that still writes one loads, and
  the loader drops the value, so the canonical record, the emitter and a rule
  never see it. An open task that writes one fails with a hint to its `x-`
  spelling, and `mt add` refuses a template or a `--set` that writes one. A name
  the core reads, or one `[tasks.fields]` declares, fails the load.

- **An `x-` field must be declared or retired.** A task file may write an
  `x-<ns>` name only when `[tasks.fields]` declares it or `[tasks.retired]`
  lists it. The prelude reads the declared names from a `mindtape-declared`
  input beside the retired list, and the loader applies the same rule to a
  cold harvest, a cache replay and a 0.2.0–0.4.0 marker. An undeclared name
  fails with `undeclared x-field: x-team; declare it in [tasks.fields.x-team]`.
  A filter, a sort, a column and `mt set` read only a declared field, `mt import`
  refuses a record that carries an undeclared extra, and validation refuses one
  that a hand-built task carries.

- **A filename template resolves a field the config declares.** `[tasks.naming]
  stem` resolved a date and a slug, and passed every other name through as
  literal text. `stem = "{kind}-{slug}"` filed `{kind}-fix-the-thing.typ`, and
  `{x-team}` drew an unknown-macro refusal. A template reads any field
  `[tasks.fields]` declares, from the value the run collected for it. `{kind}`
  files `fix-the-thing.typ` and `{x-team}` files `alpha-the-thing.typ`. A name
  the config doesn't declare draws a refusal that lists every name a template
  may use. A declared field the run left without a value says so instead. A
  project declares `kind` and the template reads it like any other field.

- **A field's `type` may be a union of shapes.** A leaf that is `neutral` bare
  or a record with a reason had no declaration, because `oneOf` and `anyOf`
  drew a refusal at every position. Both keywords now join the subset, and each
  branch is a schema of its own. `mt` reads one branch of each kind: `field`
  follows the record branch, `parse_text` follows the scalar branch, and
  `is_scalar` answers false. A union with two scalar branches or two record
  branches fails the load, and the refusal names the second branch. A `const`
  or an `enum` with no `type` names the atoms its values belong to, so
  `{ const = "neutral" }` is a branch a project can write.

- **A field's `type` may point at another schema file.** A project that keeps
  its schemas in files copied each one into the config, and a `$ref` was
  refused at every position. `type = { "$ref" = "schemas/x-points.json" }` now
  reads that file, and the schema it holds sets the field's shape and its
  constraints. The path resolves against the directory of the config file that
  declared the field, and a `$ref` inside a referenced file resolves against
  that file's own directory. A chain that reaches a file it already read fails
  the load, as does a missing file or one that does not hold JSON, and each
  names the field it belongs to. `mt config show --resolved` prints the `$ref`
  the author wrote. A keyword beside `$ref` stays refused, because draft
  2020-12 applies both and a shape that holds two schemas is the union `20m`
  lands.
- **`mt set` writes one leaf of a record field.** A record field was the one
  thing `mt set` could not reach, so a project that rated its goals in
  `x-goals` kept that field a hand edit. `mt set 7tw
  x-goals.product.readable-tasks.effect=helps` now rewrites that one value and
  leaves every other leaf, its order, its line breaks and its prose as the
  author wrote them. The literal comes from the leaf's declared `type`, the
  same as a scalar field's. A key the dict lacks appends at the end of the
  literal, and a record the task lacks becomes a new `task.with(…)` argument,
  so `mt add --set x-box.x=1 --set x-box.y=2` files a task with both leaves.
  The write goes through the pre-write check, so a value the project refuses
  never reaches the file. A key the declared type does not carry reads as an
  unknown field, and a list inside a record stays a hand edit.

- **A label heads an `x-` column.** The header came from the column's key, so a
  project could not choose the word its own table shows. `[ls.columns.<key>]
  label` sets it: `label = "GOAL"` on
  `[ls.columns."x-goals.product.readable-tasks.effect"]` prints `GOAL` over
  that column. A column with no label keeps the shortest-unambiguous-suffix
  rule, and `--format csv` keeps the key, so a spreadsheet still reads a stable
  name. Config load refuses a label that reads the same as another column's
  header, ignoring case, and names both columns. A built-in column keeps its
  header, and config load refuses a label there too.

- **A field's `type` constraints are enforced.** `type` takes a JSON Schema, and
  `mt check` read only the shape it spelled: `type = { type = "integer",
  minimum = 1 }` accepted `0`, and `enum`, `pattern` and `format` were carried
  and never asked. Each `[tasks.fields.<name>]` now compiles its schema once per
  config load, and a value the constraints reject draws a refusal naming the
  schema and the key that declares it. A schema the validator cannot compile,
  such as a `pattern` that is not a regex, fails the load under the field's own
  key. The shape check still runs first, so a value of the wrong type reads as
  it always did, and a record stays closed: `additionalProperties` defaults to
  `false` here, the one deviation from JSON Schema.

- **A declared `x-` field renders as an `mt ls` column.** The column vocabulary
  accepted a project's own field, and the renderer dropped it, so the field
  reached `--json` and nothing else. `mt ls --columns slug#,title,x-machine`
  now prints it, and `--format csv` emits it under its key, so a spreadsheet
  reads the field beside the built-ins. The header is the shortest suffix of
  the key that no other column in the table shares, with the `x-` prefix
  dropped: `x-machine` reads `MACHINE`, a lone
  `x-goals.product.readable-tasks.effect` reads `EFFECT`, and two columns
  ending in `effect` read `PRODUCT.EFFECT` and `PROCESS.EFFECT`. A column that
  runs out of segments falls back to its full key, so `x-b.c` beside `x-a.b.c`
  reads `X-B.C` and `x-status` beside the built-in `status` reads `X-STATUS`.
  The cell renders by the field's declared `type`: a number as its digits, a
  `bool` as `true` or `false`, a `date` through `[ls] date-format`, a list
  joined with commas, and a `string` as written, with a missing value blank. A
  bare `mt ls` shows a declared column only when its `when` holds, and an `x-`
  column with no `[ls.columns]` entry of its own defaults to `named()`, so the
  default table stays as it is.

- **`values`, `default` and `example` take the literal a field's `type`
  spells.** A `values` entry was a string, so a `number` field's allowed values
  took text form and compared as text: `values = ["3.0"]` loaded, then matched
  nothing, because a task holding `3` renders `3`. Each entry is now the literal
  the type spells — `values = [1, 2]` for a `number`, `[true]` for a `bool`,
  `["2026-01-01"]` for a `date`, `["alpha"]` for a `string` or a `["string"]` —
  and config load refuses one the type cannot read, naming the entry and the
  type. The comparison is canonical, so `["3.0"]` on a `number` field matches a
  task holding `3` and `["2026-1-1"]` on a `date` matches `on(2026, 1, 1)`, and
  a `date` field reaches the same verdict on a cold load and a warm one. A list
  field's `values` covers every element and reads a duplicate canonically, so
  `(3, 3.0)` is one entry twice. `values`, `default` and `example` are refused
  on a record, whose values belong to its leaves. `mt add` offers a non-string
  field with `values` as its scalar kind with the values in the prompt, and
  `mt check` enforces them.

- **`mt add` reaches a project's own `x-` field.** A declared field was the one
  name `mt add` called unknown, so a project could not fill it when it filed a
  task. `mt add "Fix login" -- x-machine=alpha` and `mt add --set x-machine=alpha`
  now write the literal the field's declared `type` spells, and `--set
  x-owners+=max` appends to a declared list. The refusal for an unknown key
  lists the project's declared `x-` fields beside the core ones, and a record
  field or a dotted path is refused with a hint naming the hand edit. A
  template that declares `slot("x-machine", …)` keeps working: the slot wins
  over the field, and a `task.with(…)` argument named `x-machine` aliases its
  slot, so `x-machine: slot("machine")` fills `--set machine=alpha`. An
  `[[on.add]]` action may `set`, `append` or `derive` a declared field, and a
  `dir` template may expand one, so `dir = "tasks/{x-machine}"` works.

- **A declared `x-` field is an `mt ls` column name.** The column vocabulary was
  a fixed list of eleven, so a project's own field had no column and no flag
  selected one. `--columns x-machine` now accepts a field `[tasks.fields]`
  declares, and so do a view's `columns`, an `[[ls.rules]]` `columns` override
  and `[ls] columns-order`. A dotted path reads a leaf of a declared record, as
  in `--columns x-goals.product.effect`, resolved through the field's `type`. A
  column needs a declaration, always: an undeclared `x-` name is refused with
  the nearest declared one, a dotted path whose root is undeclared names the
  table to declare, and a declared record root names a leaf, because
  `--columns x-goals` would print an empty column. `[ls.columns."<dotted>"]`
  takes the same name, quoted so TOML reads it as one key.

- **`mt set` writes a project's own `x-` field.** A declared field was the one
  name `mt set` called unknown, so it stayed a hand edit that skipped the
  validation every other write runs. `mt set <task> x-machine=alpha` now writes
  the literal the field's declared `type` spells: a string quoted, a number
  bare, a date as `on(y, m, d)`, a bool as `true`, a list as an array. `+=`
  appends to a list field and refuses a scalar one, the same as `tags`. The
  refusal for an unknown name lists the project's declared `x-` fields beside
  the core ones, `mt set --help` prints them, and the shell completer offers
  them. A record field is refused with a hint naming the leaf path to set
  instead.

- **A refused `x-` value names the nearest allowed one.** An `x-` field's
  refusal said only that the value was wrong, while a bad tag spelled out the
  nearest one. A `[tasks.fields]` entry with `values` now carries the same two
  hints, and its new `noun` key names what the values are: `noun = "machine"`
  reads "`alpa` is not an allowed machine". `value` is the default, so an entry
  that names no noun reads as it did. `assignee` and `tags` keep their own
  nouns, a wrong-typed value keeps its `type` hint, and a missing required
  field gets none.

- **A `[tasks.fields.<name>]` entry declares its `type`.** An `x-<ns>` field's
  type was whatever the task happened to write, so one slot held a number, a
  string and a list at once and nothing said which the project meant. `type`
  takes the same type expression a collector's `returns` spells: `"number"`,
  `"bool"`, `"date"`, `["string"]` for a list, or `{ x = "number" }` for a
  record. It defaults to `"string"`, `mt check` refuses a value of the wrong
  type with a hint naming the key, `mt config show --resolved` prints it, and
  the generated schema offers the atoms to an editor. `mt add` takes a required
  field's slot kind from its type, so a `number` field files a number rather
  than a quoted string. `type = "path"` is refused on a field, which has no
  path reader, and `kind` stays one string.

- **`stdin_tty()` in the condition language.** `tty()` reads stdout alone, so a
  harness that shows output on a terminal and hands its shell `/dev/null` was
  treated as a person: `verify-when = "!tty()"` skipped both the check and the
  `[[on.add]]` hooks there. `stdin_tty()` exposes the other stream, so a
  project writes `verify-when = "!tty() || !stdin_tty()"`. `tty()` keeps
  meaning stdout, so column visibility, colour and hyperlinks are unchanged.

- **A benchmark harness for the load path.** `crates/mindtape/benches/` holds a
  criterion suite over `load_project` (cold and warm, at 100, 1000 and 2000
  tasks), filter parsing, filter matching and the default sort, plus the
  fixture generator that writes a deterministic N-task Git repository under
  `target/bench/`. `just bench::suite` runs it, `just bench::save <name>` and
  `just bench::compare <name>` turn it into an A/B against a saved baseline,
  `just bench::run` times the real binary end to end with hyperfine (warm,
  cold and no-cache), `just bench::profile` attributes the warm path's CPU to
  a function with callgrind, and `just bench::syscalls` attributes a cold run
  to a syscall with strace. Both run unprivileged, unlike a sampler.
  `examples/large` and its
  shell generator are gone: the fixture lives with the benchmarks now.

- **A CI gate on instruction counts for the CPU-bound benchmarks.**
  `crates/mindtape/benches/instructions.rs` runs `filter/match/2000` and
  `sort/default/2000` once each under callgrind and compares the retired
  instruction count with a ceiling in that file, so the verdict is the same on
  a shared runner as on a laptop. `just bench::instructions` runs it, and
  `ci.yml`'s `Bench (instructions)` job gates every push on it. The wall-clock
  suite stays a local tool, and a new nightly workflow saves a criterion
  baseline artifact for the cold path, which spends its time blocked and so
  stays invisible to an instruction count. `nix/dev/iai-callgrind-runner.nix`
  builds the runner binary the harness shells out to.

- **Every open task's `AS-IS` opens with one plain line that carries the
  essence.** The `mindtape:tasks` pack adds `open-as-is-with-the-essence`,
  which refuses an `AS-IS` whose first line is a bullet, a marker or a
  fragment, or does not end with a period or a colon. The line comes before
  the numbered steps, so `write-as-is-as-numbered-steps` still passes. The
  `as-is` slot in every template takes the line first, and this repository's
  backlog and the `api-service` fixture carry it.
- **The prelude keeps the goal mechanism, not a goal policy.** A `check` rule
  with `field = "markers"` still reads the metadata a task body emits, the
  reserved input `@local/mindtape:0.5.0` ships. The goal DSL itself is project
  Typst: this repository keeps `Helps`, `Hinders`, `Neutral`, `goal(...)`,
  `adopter`, `maintainer` and `check-goal-over(product, process, markers)` in
  `truth/goal-dsl.typ`, and an adopter writes its own module. The goal
  registries and `truth/lib.typ` import that module and wrap the check with the
  product and process goals.
- **`mt add` templates write goals as body markers.** Every active template in
  `.mindtape/templates/` imports generation 2 and replaces its ten `x-goals`
  fields with one required `goals` raw slot after `Dogfood`. The slot's value
  carries the whole `== Goals` section, and its example rates every goal with
  one `#Helps` and nine `#Neutral`. The editor scaffold comment-prefixes a
  multi-line default and renders a raw default or `--set` value as a block
  scalar, so the buffer stays valid YAML with comments on or off. The five
  sweep templates take the same slot and pass `goals_with_one_helps` from
  `contrib/ask-refactoring.sh`.
- **The goal check reads the markers a task body emits.** An open task rates
  every goal under one `== Goals` section after `Dogfood`, with
  `#Helps(adopter, to: <goal>)[why]`, `#Hinders(maintainer, from: <goal>)[why]`
  or `#Neutral(...)`. This repository's `truth/prelude/2/lib.typ` adds the goal
  values beside generation 1's prelude, and `truth/lib.typ` keeps
  `check-goal-over` over the two registries. `.mindtape/config.toml` switches
  `give-every-goal-verdict` to `field = "markers"`, adds the project allowlist
  and the four `Goals` rules, and gives every open task the check. Closed
  history keeps the old field as data, and a reopened task must move its goals
  into `== Goals`.
- **A rebuilt task file can carry the project's own imports.** `[tasks]
  emit-imports` lists root-absolute `.typ` modules, and `mt import` writes one
  `#import "<path>": *` per entry before the prelude import and the body, so a
  task rebuilt from JSON evaluates when its body calls a project helper.
  `emit_task_with` is the new library entry point, `emit_task` stays the
  no-import wrapper, and a project with no entry writes the same file as
  before. Config load refuses an entry that is not root-absolute, climbs with
  `..`, is not a `.typ` file, or names a module the project lacks.
- **A Typst check can read the metadata markers a task body emits.** A `check`
  rule with `field = "markers"` hands its function an array of `(label, value)`
  dicts in document order. Each dict holds the marker's Typst label (`none`
  when it has none) and the whole value the marker carries, and a task whose
  body emits none gets an empty array. It is the one reserved check input, not
  a canonical field. The loader keeps every marker except `mindtape.task`, and
  the content-hash cache stores that list, so a warm load reports what the cold
  eval did. No listing or eval output changes: the check input is the only
  consumer.
- **`just orient` starts a session in this repository.** The recipe in
  `.just/session.just`, aliased in the `Justfile` because a module path
  namespaces its recipes, makes four `mt` calls and prints one screen: the
  project's roots and statuses from `mt config show --json --resolved` through
  `contrib/jq/reports/essentials.jq`, the open count from one `mt ls --json`
  pass over every task, the templates `mt templates --json` lists, and the
  commands `mt allow --status --json` reports. Only the listing reads the task
  files. The four `[group("advisory")]` recipes move to `.just/advisory.just`,
  so their invocation gains the module name, as in
  `just advisory ask-refactoring`.
- **`contrib/jq/` splits its adapters from its reports, starting with the
  essentials report.** The three tracker adapters move to
  `contrib/jq/import/`, unchanged, with their fixtures. `contrib/jq/reports/`
  holds views over `mt config show --json --resolved`: `essentials.jq` prints
  the project's roots and exclusions, statuses, actors and roles, the priority
  framework with its bounds and inputs, difficulty, estimate, kinds, link
  kinds, comments, extensions, templates, the commit trailer and run, the
  hooks, the `[rm]` filter, the tags, the views, the dictionaries, the derived
  fields, and each rule with the moments it fires at. A section the project
  leaves empty prints empty. `just meta::jq-reports` runs each report against
  `contrib/jq/fixtures/config.resolved.json` and fails on a top-level config
  key the report neither prints nor lists in its `dropped` array.
- **A user-facing string can no longer name a repo-local `just` recipe.** A
  hint that says `just check` names a command a reader in another project
  cannot run, so `just lint::no-just-in-output` fails it, naming the file and
  line. The scan reads the recipe names from the `Justfile`, so a renamed
  recipe cannot slip through, and it lets a doc comment through because a user
  never reads one. The reflected help text gets its own test: `just ` appears
  in no `about`, `long_about` or argument help.
- **`mt allow --status` lists the commands without recording the approval.** It
  prints each `[[tasks.waits]]` checker, each `[[on.flip]]` and `[[on.rm]]`
  `run`, and each `[go]` and `[add]` editor the config declares, under one line
  saying whether the repository allows them all, and writes nothing. `--json`
  prints the same list, with each site's `kind`, `moment`, hook `label` and
  `command`. Bare `mt allow` still records, and prints the same table under an
  `allowed` line.
- **`mt templates` lists the templates `mt add` files from.** Each line gives
  the template's name, the `kind` it sets, its slot count, and `default` on the
  one `mt add` picks. It reads the same template files `mt add` reads, so a
  template a directory pack supplies appears without a config change, and
  `--json` carries the same list under
  `schema/output/templates/1.schema.json`. The hidden `mt add --list` alias
  retires with it, so `mt templates` is the one spelling, and
  `mt add --template` points at it.
- **`mt dicts` lists the project's dictionaries.** Each line gives the
  dictionary's name, the entry count it resolved to, its case, and its source:
  `inline` for `values`, a `path` file or a built-in, or `include:` naming the
  dictionaries it unions in, so a dictionary built from the two shipped word
  lists shows their count together. `mt dicts <name>` prints one dictionary's
  entries, and `--json` carries the same list.
  `schema/output/dicts/2.schema.json` records the source, and `dicts/1` stays
  for the shape the listing printed before.
- **`mt config show --resolved` prints the config `mt` uses.** The default view
  prints what the layers set, so a rule with no `severity` shows no level at
  all. `--resolved` prints the loaded config instead, every default filled in,
  and `--json` mirrors it. Written back as
  `.mindtape/config.toml`, the output resolves to itself. It leaves out
  `extends`, `disable` and `[pack-sources]`, which say how the layers combine
  rather than what the config does, and it refuses to combine with `--origin`
  or `--defaults`, which answer other questions.
- **`mt fix` reports the summary, and `-v` and `-q` pick the detail.** A
  `--check` run now prints each rewrite and the closing count instead of a
  `kept` row per file the scan leaves alone, which on this repo's backlog was
  923 rows saying nothing needs fixing. `-v` restores the `kept` rows, and
  `-q` doesn't print while a run succeeds, in either mode, while every
  diagnostic still prints: `mt fix --all --check -q` is a gate that reads one
  line per problem and nothing on a clean tree, as `mt check -q` does. A write
  keeps its rows.
- **A filter expression decides whether `mt add` verifies.** `[add]
  verify-when` takes a condition over the run's own facts, so `!tty()` checks
  only a run without a terminal: a person at a terminal files an incomplete
  task, and a script or an agent still gets the refusal. Absent, every run
  checks, so a project that says nothing keeps today's behavior. `--verify` and
  `--no-verify` override the expression for one call. A run that skips the
  check leaves an unfilled required slot as its `slot(...)` call, runs no
  `[[on.add]]` hook, and ends on a note naming `mt check`, which lists what the
  task is missing.
- **A task root can exclude paths.** `[[tasks.roots]] exclude` takes globs,
  relative to the root, whose matches are not task sources under it. Another
  root can still admit them, so a root of `.` excludes `docs/**` while a
  `docs/tasks` root keeps loading. `mt add` refuses a destination the root
  excludes, and an invalid glob is refused at config load.
- **`[[on.rm]]` runs actions when `mt rm` removes a task.** It takes the same
  `when` and `actions` as `[[on.flip]]`: an action prints a message, lists tasks
  or runs a command, and a command with `gate = true` refuses the removal before
  any file is deleted. The hook merges across packs and layers by `name` like
  `[[on.flip]]`, and `mt config show --resolved` prints it.
  `[rm] default-filter` stays the command's own config.
- **`mt check` can run a project's own message check.** `[commits] run` names
  a command that `mt check --commit-msg` and `mt check --commits` run once per
  message, from the project root, with the message on stdin. A non-zero exit
  fails the check and each output line is reported under the commit's id.
  This repo points it at Vale, which refuses a subject over 72 characters, a
  non-imperative opener, a history word, an em dash, a shouted word, a
  `Co-Authored-By` trailer or a `Generated by` line.
- **An `[[on.add]]` `dir` takes date macros.** `{date}`, `{date:FMT}`, `{yy}`,
  `{mm}` and `{dd}` expand from the pinned or system date, with the same tokens
  as `[tasks.naming] stem`, so `dir = "tasks/{date:YYYY}-{date:MM}"` files a new
  task in its month folder. An unknown macro, or a format that expands to a path
  separator, is still refused.
- **`[templates] check-defaults` checks the task each template files with its
  defaults.** Off by default, because a template may leave a goal `neutral` so
  `mt add` refuses an unrated task. On, a default that a rule refuses fails
  `mt check` even when the example beside it passes, so a goal added to a
  project's goal list fails every template that has not rated it yet.
- **The `mt add` editor scaffold shows each slot's example and a `date` slot's
  format.** With `[add] comments = true`, the comment above an entry carries the
  slot's `example`, and a `date` slot spells `YYYY-MM-DD` with a sample, so
  `17.11.2026` no longer reads as a valid answer. A `date` slot with a default
  pre-fills it, and an entry you leave untouched keeps that default.
- **A conflict marker left in a tracked file fails `just check`.** A
  hand-resolved merge can leave git's three marker lines in a file, and no
  other gate reads a file for them: commit 28cafc4b landed a `CHANGELOG.md`
  holding all three, and 44 gates passed on that tree and on the next commit.
  `just lint::conflict-markers` reads `git ls-files -z` in one pass and fails
  naming the file, the line and the marker. A doc that must quote one takes
  the scanner's `ignore` array.

- **A declared field reads `format = "date-time"`.** A leaf declared
  `{ type = "string", format = "date-time" }` is a timestamp,
  `YYYY-MM-DDTHH:MM:SS`, validated at load and compared as an instant rather
  than as text. `now()` returns the current instant, so `x-reviewed.at < now()`
  holds for a review at 08:00 today, which a text compare against a bare date
  could not tell. A `date` field truncates a `date-time` literal to its date,
  so `x-due == now()` still holds on the due day and `x-due < now()` still
  means overdue; a `date-time` field reads a `date` literal as its start of
  day. A `format` `mt` doesn't read is refused with the three it does as the
  hint. A pinned `$MINDTAPE_NOW` fixes the day alone, so `now()` reads midnight
  there and a pinned run stays reproducible.

- **`into_terminal()` matches a flip into any status the legend marks
  terminal.** A hook that acts on a closed task writes `when =
  "into_terminal()"` instead of naming `done`, `cancelled` and `failed`, and a
  status a project marks `terminal = true` later needs no edit to the hook. The
  scanner rewrites the call per transition, as it does `into("name")`, so the
  whole filter language composes with it. A legend with no terminal status
  refuses the call at load, and so does an `[[on.rm]]` `when`, because a
  removal stamps no status. A `scope = "task"` commit rule has no target
  status, so the call stays an unknown function there.

- **A flip moves a task into a folder: `after = [{ dir = ".archive" }]`.** A
  project archives a closed task with a hook instead of a strategy in the core.
  The folder is project-root-relative, the file keeps its name, and `mt`
  creates the folder when it is missing. Every inbound edge follows the file to
  its new relative path, and the moved task's own outbound edges follow it too.
  A folder outside every task root takes the task off the board: its inbound
  edges become a SWHID when git can recover the file, and `mt` strips them
  otherwise. `dir` takes the date macros `{date}`, `{date:FMT}`, `{yy}`, `{mm}`
  and `{dd}`, and nothing else. It is `after`-only, the first matching hook's
  `dir` wins, a destination file that already exists refuses the move, and a
  task already in the destination stays where it is. The `dir` property is
  optional, so `config show --json` keeps schema 13.

### Fixed

- `datetime.today()` honors time zone offsets in tasks, filters and rules.
  `MINDTAPE_NOW` pins all three to midnight UTC on the given date. `mt` no
  longer caches task results that depend on the clock.

- `mt mv`, `mt rm` and a flip’s `dir` action check the resulting task set
  before moving or deleting files. A rename no longer counts both names.
  A deletion cannot silently break a project rule on an untouched task.
  Moves refuse unexpected field changes, and `mt mv` refuses self-links.

- **Check the evaluated edit before writing.** `mt set`, `mt review`,
  `mt flip`, `mt link` and `mt recur` refuse an edit if a helper or spread
  overrides the requested value or changes another task field. `mt rm`
  checks each rewritten survivor before deleting anything. `mt recur`
  updates the count inside `recur:`, not an unrelated call in the file.
  A header edit refuses multiple `task.with(…)` calls instead of guessing
  which one produced the task.

- **`mt rm` keeps sibling links safe.** If removing a target would also
  strip another target from the same call, `mt` asks you to split the call
  before it deletes any files.

- **`mt ls` and `mt check` no longer prepare the same filter for every task.**
  A query builds only the fields and helpers it needs. A query that reads
  `task` still gets the whole record.

- **The docs budget runs as a gate.** `just docs::budget` carried the `gate`
  tag, but no `just check` arm ran it: `docs::check` called the script in its
  own body, and mmz records a pass only for the recipe it runs. The record
  never refreshed, so every close needed a manual `just mmz docs::budget`. The
  budget now depends on `docs::check` and `_check-build` runs it in place of
  that recipe, so one arm builds the site and checks the budget under a name
  mmz records.

- **A gate-tagged rule that no `just check` arm reaches fails the gate.**
  `just meta::gate-drift` reads the tag from `.mmz/config.yaml` and the arm set
  from the recipe graph, with recipe dependencies as edges, and names any rule
  the walk misses. The desync above cannot land again.

- **The rustdoc gate starts from an empty `target/doc`.** cargo's doc
  fingerprint outlived the directory, so the gate passed with no crate output,
  and the source change that invalidated the fingerprint handed rustdoc a
  directory it grew without bound on. `cargo clean --doc` drops the directory
  and the fingerprints together, and the recipe refuses a pass with no crate
  index.

- **A changelog edit re-runs two gates, not the docs build.** `CHANGELOG.md`
  left the `docs` scope for a `changelog` scope of its own, which
  `outdatty::check` and `lint::size` name. Those two read the file; the docs
  gates do not.

- **A clock-unit `ago()` keeps its time of day.** `modified >= ago("3 hours")`
  compared as "modified today", because a `date` field truncated the span's
  timestamp to its date. A span with hours, minutes or seconds is an instant,
  so the field no longer truncates it and the filter reads the last three
  hours. A calendar span and `now()` still truncate, so `modified >=
  ago("1 day") && modified < now()` is still yesterday.

- **A dotted path in a command-line filter is checked against its declared
  type.** `mt ls 'x-reviewed.when < now()'` on a declared record exited 0 and
  printed an empty table, so a typo looked like a filter that worked. It now
  exits 2 with the message a stored filter prints, without the config location:
  `` error: `x-reviewed.when` is not a field of `x-reviewed` `` and the type the
  root declares as the hint. A path under a scalar leaf is refused the same
  way, and a record that `additionalProperties` opens accepts any key, since
  its type declares no leaf to miss. `mt ls --sort x-reviewed.when` names the
  declared type instead of a core field the typo resembles, and a view's `sort`
  and `[ls] default-sort` take the same hint.

- **A sort on a record root is refused.** `mt ls --sort x-reviewed` on a
  declared record exited 0 and sorted nothing, so the listing looked sorted and
  wasn't. It now exits 2 and names a leaf that sorts, in the words `--columns`
  already uses for the same root: `hint: name a leaf, such as x-reviewed.at`. A
  scalar root still sorts, and a list root still sorts by its joined text. A
  view's `sort` and `[ls] default-sort` take the same rule, since they read the
  same predicate.

- **`mt add` drops a template's comment from the task it files.** A template
  documents itself with a comment beside the slot it explains, and under
  `[tasks.comments] policy = "forbid"` that comment reached the filed task and
  failed `mt check`. `mt add` now strips the template's comments before it
  fills the slots, so the template keeps its note for the maintainer reading
  `.mindtape/templates/` and the task it files carries none. `allow` and `warn`
  keep every comment, and an `allow-pattern` match survives `forbid`, since the
  strip and the check read one predicate. A comment a caller writes in a slot
  value survives too: the strip runs before the slots are spliced.

- **`mt config show --resolved` checks the resolved config against the
  schema.** A key the config schema doesn't carry now fails at its file and
  line, with the nearest known key as a hint, rather than printing a line `mt`
  ignores. The check reads the same schema `mt schema` writes, so a new config
  key needs no second list. The collected view keeps printing what the layers
  declare.

- **Every unknown config key carries its own file and line.** A config with
  two stale keys now locates both, whatever order the merged table lists them
  in, instead of locating only the first one it walks. A nested key and an
  array entry keep their own place too.

### Changed

- `mt` uses Typst 0.15.1. Building from source requires Rust 1.92.

- `mt add`, `mt templates` and `mt check` use the `built-in` starter only
  when neither the project nor its packs supply templates. Projects with
  templates must set `[templates] default` or pass `--template`, even for
  `task.typ`. Replace explicit requests for the old starter with `built-in`.

- **`--sort` takes a collection of text.** `--sort tags` orders by the joined
  tags, the rule an `x-<ns>` list already follows; it used to read as an
  unknown field. A name that resolves to a list of records has no order, so
  `mt ls --sort links` says it holds a list of edge records, which has no
  order, instead of suggesting a misspelling. The docs fields table lists both
  collections through `mt _cli --json`, so a page never hand-writes whether one
  sorts.

- **A boolean is a value, not the text `"true"`.** A field declared
  `type = "boolean"`, a dictionary property and a collector that
  `returns = "boolean"` carry a boolean, so `x-shipped == true`,
  `--sort x-shipped` and a display rule's `when = "value == true"` read one
  value. False orders before true, and a table cell still reads `true` or
  `false`. A comparison literal reads as the field's type, so `== "true"`
  matches, the way `x-count == "3"` reads a number; a word that spells neither
  is incomparable to it, so only `!=` holds.

- **`links()` is `has_link()`.** The predicate held the word the expression
  language gives a task's edge list, and one registry cannot hold both. Every
  filter, rule, view and `mt ls` argument writes `has_link("kind")`; there is
  no alias, and the old spelling fails as an unknown function. `links` stays
  free for the field.

- **A hook's `actions` is now `before`, and every hook has an `after`.** The
  key said what runs but not when, so `[[on.flip]]`, `[[on.rm]]` and
  `[[on.add]]` all spell their pre-write list `before`, and all three carry an
  `after` list too. There is no alias: a config that keeps `actions` fails to
  load with an unknown key. Both lists run once per task, so `mt flip`'s
  `after` runs once per landed task instead of once per command, and `mt add`
  and `mt rm` run theirs once the file is written or gone. `mt flip`
  revalidates after `after`, so the check sees the file where `after` left it.
  `gate` stays a config error in every `after`, and a failing command only
  warns. `MINDTAPE_FLIP_TASKS` is gone: an `after` command runs for one task,
  so it reads `MINDTAPE_TASK_FILE` and `MINDTAPE_TASK_STEM` like a `before`
  one. `mt rules` lists a flip or rm action under `before[<slot>]`. The
  `config-show` schema moves to version 12, and `mt add --describe=json` names
  a hook's two lists `before` and `after` under the `describe` schema's version
  3.

- **The examples write `x-due`.** Every example task writes `x-due:` and every
  example config declares `[tasks.fields.x-due]` with a noun, an example and
  the overdue `display` rule. The api-service views sort, filter and column on
  it, and its default listing keeps the date column and the date ordering
  through `[ls] default-sort` and `[ls.columns.x-due]`. The `personal` preset
  declares the field and sorts on it, and the Taskwarrior and todo.txt jq
  adapters write the date to `extras.x-due` rather than the canonical `due`
  key. The core `due` field still exists; the cut lands next.

- **The core names no field, and the canonical record drops `kind`.** A project
  that keeps the field writes `x-kind:` and declares `[tasks.fields.x-kind]`;
  the ordinary `x-` path carries the value in `extras`. `kind` leaves every
  canonical record, `mt ls --json`, `mt eval --json` and `mt import` alike,
  and the `ls` and `task` schemas move to version 2. Every template, example
  and fixture writes `x-kind`, and the prelude drops its `kind` argument in
  0.6.0 below.

- **The prelude drops `kind`.** `@local/mindtape:0.6.0` has no core `kind`, so a
  task writes `x-kind` and declares `[tasks.fields.x-kind]`. The loader reads a
  retired name from the marker's `fields` or `extras`. A 0.6.0 leftover lands
  in `extras`, while the archived 0.5.0 snapshot keeps `kind` in `fields`, so a
  project that lists `kind` in `[tasks.retired]` still loads a terminal task
  filed against 0.5.0 and drops the value. An open task fails with the
  `x-kind` hint. `mt install` still writes every supported version, 0.2.0
  through 0.7.0.

- **The core drops `assignee`; a project declares `x-assignee`.** The field was
  the last one the core carried that a project could declare, with a
  `[tasks.assignee]` table beside the general `[tasks.fields]` path. `assignee`
  leaves `CORE_FIELDS` and `Task`, and the value travels in `extras` as
  `x-assignee`. A project declares `[tasks.fields.x-assignee]`, its enum may
  reference a `[dicts]` entry, and `[tasks.retired] fields = ["assignee"]`
  keeps the old spelling on a terminal task. A filter, `--columns`, `--sort`,
  `mt set`, `--set`, `--assignee`, an add hook, an import map and an open task
  file that still name `assignee` each fail with a hint to `x-assignee`. The
  `ls`, `task`, `eval` and `set-ls` schemas move to version 3 and
  `config-show` to version 6.

- **The prelude drops `assignee`.** `@local/mindtape:0.7.0` has no core
  `assignee`, so a task writes `x-assignee` and declares it. `mt install`
  writes every supported version, 0.2.0 through 0.7.0, and a task pinned at
  0.6.0 still reads.

- **The `mindtape:tasks` pack declares `x-kind`, not `kind`.** Its section,
  example and anchor rules now read `x-kind`, and every shipped template and
  this repo's backlog writes it. A project that extends the pack and still
  wants `kind` declares that field itself.

- **`kind` takes the ordinary declared-field paths.** `mt import` checked a
  canonical `kind` against its declared `enum`, and `mt add` spliced a `kind`
  slot through a reader of its own, though both had a general path beside them
  that already covered a `[tasks.fields.kind]` declaration. The declared-field
  loop now yields the one required `kind` slot, in name order after `estimate`
  and on the same path as an `x-<ns>` field, and the ordinary validator alone
  refuses a value outside the declared `enum`.

- **A project decides whether a record type is closed.** A record whose `type`
  wrote no `additionalProperties` read as closed, and a project could not change
  that. `[tasks.schema] additional-properties` now answers for those records, and
  `false` keeps them closed. A field's `type` that writes the keyword still
  decides for itself, so `additionalProperties = true` opens a record and
  `false` closes one. `to_schema()` writes the keyword only when the schema
  wrote it, so `mt config show --resolved` prints the schema its author wrote.
  The project setting reaches a record a `$ref` file holds, so the same record
  reads the same inline or in a file.

- **Five refusals of a legal schema shape say only that `mt` doesn't support
  the shape.** An empty schema, an `enum` on a record, a `format` on a
  non-string and a `null` inside an `enum` each named a spelling to write
  instead or a reason from `mt`'s own config format. A schema the validator
  will not compile appended the `jsonschema` crate's own message. Each refusal
  says `mt` doesn't support the shape, and the library text stays out of the
  message.

- **The config page states the `$ref`, the union and the closed record.** The
  page listed `path` and `date` as atoms beside `string`, said `parse_text`
  follows a union's string branch, and claimed every refusal spells out the
  path to the leaf. A `$ref` resolves against the directory of the config file
  that declared the field, and `mt` closes a record unless
  `additionalProperties` opens it. `path` and `date` are bare-string
  shorthands, and a `type` array spells `"string"` with `format`. `parse_text`
  follows the scalar branch, and a refusal about the whole value stops at the
  field name.

- **A legal schema shape `mt` refuses says only that it is not supported yet.**
  A `format` other than `path` or `date`, a boolean schema, an open record, a
  `$schema` naming another draft, `const` beside `enum` and `properties` on an
  array each drew a hint naming a spelling to write instead, and some called a
  legal JSON Schema shape illegal. Each now names the shape and stops. A field
  whose `type` is `path` says the same.

- **A field's example is `examples`, a list.** `[tasks.fields.<name>] example`
  held one value, or a list for a list field, and JSON Schema spells the
  annotation `examples`, an array. The key is now `examples = ["alpa"]`, and
  `mt add` shows the first entry in a required field's slot. `mt` refuses
  `example` with a hint that points at `examples`. `[tasks.assignee]`,
  `[tasks.estimate]`, `[tasks.priority]` and `[tasks.difficulty]` keep
  `example`, because each fills one value.

- **A schema refusal names the leaf it rejects.** A record's leaf carries its
  own `enum`, `const` or `pattern`, and a refusal spelled out the whole record
  and the whole schema. `mt check` reports the path to the leaf, as in
  `x-goals.product.readable-tasks.effect`, and offers the nearest value the
  validator allows. A refusal about the whole value keeps its own message.

- **A refused keyword says `mt` doesn't support it yet.** Each refusal named a
  spelling to write instead, and that spelling was `mt`'s own: `oneOf` pointed
  at `type = ["string","object"]` with a `[[tasks.rules]]` check, which says
  something the standard doesn't. The refusal now names the keyword and stops.
  A misspelling still draws the nearest allowed name.

- **The docs spell a field's `type` the way `mt` reads it.** The config page
  called a one-element array a list, listed `bool` and `int` as atoms, and
  wrote a record as `{ count = "number", files = ["path"] }`. `mt` refuses all
  three: a shorthand cannot sit in a `type` array, the atoms are `boolean` and
  `integer`, and a record spells `type = "object"` with `properties`. The
  config, rules and filters pages spell a list as
  `{ type = "array", items = "path" }`, and the config page spells a record as
  `{ type = "object", properties = … }`.

- **A field's allowed values live in `type`'s `enum`.** `[tasks.fields.<name>]
  values` sat beside `type`, and `type` is a JSON Schema, which already spells
  an allowed set as `enum`. The key moves inside: `type = { type = "string",
  enum = ["alpa", "beta"] }`. `mt config show --resolved` prints that form, an
  `@<dict>` entry still expands at load, and `mt` refuses `values` with a hint
  naming `enum`. `noun` and `values-when` stay sibling keys, because neither
  describes a type. `[dicts.*] values` keeps its key.

- **A filter and a sort read an `x-<ns>` field by its declared type, and a
  dotted name reads a record leaf.** The write checked a declared `type` and
  the read ignored it, so a `number` field written `"3"` compared as text, a
  list tied against every other value, and `x-goals.product.effect` read
  nothing at all. `from_extra` now reads a value as the type `[tasks.fields]`
  declares, so a `number` slot never yields text and a `bool` slot never yields
  a number, and a value the type does not accept has no comparable value rather
  than a misleading one. `--sort` orders a list by its joined text, so a list
  field sorts consistently instead of tying every pair. A dotted name walks
  `HVal::Dict` in a filter, a sort and `has()`/`miss()`, declared or not, and a
  filter that names a path the declared type does not carry fails load beside
  the `derived` check. `[[ls.rules]] filter` joins the stored filters the
  warning channel reads, so an undeclared `x-` name there warns too.

- **A wrong-typed value's hint says where the type comes from.** It read
  "declare `type = "number"` in [tasks.fields.x-points]", an instruction to
  declare what the project already declared. It reads
  "[tasks.fields.x-points] declares `type = "number"`", and a field with no
  `type` key reads "[tasks.fields.x-points] declares no `type`, so it defaults
  to "string"", which says why a project that wrote `x-points: 3` gets "takes a
  string". `FieldConfig.ty` carries a `DeclaredType`, so the config remembers
  whether the key was written; `mt config show --resolved` and the schema print
  the resolved type as before.

- **The filter reads a field name without allocating it.** `restore_name` built a
  `String` for every name it read, and one comparison read its left side four
  times: `priority >= 3` allocated `priority` four times per task, and the
  literal side formatted an error message that `refuse_derived_collection`
  threw away. `restore_name` now borrows a name that needs no rewriting, and
  `identifier_of` answers which field a node reads without formatting anything.
  `filter/match/2000` falls from 35.8 M instructions to 32.1 M, and its ceiling
  drops from 37.8 M to 34 M.
- **A config with no `param()` never builds the config schema.** `param()` is a
  pack feature, and finding the keys that hold expressions meant generating the
  whole `Config` JSON Schema at runtime and walking it. A project without a
  pack parameter skips both, which is most of a small project's config load.
- **A warm load hashes each dependency once, not once per task, and replays a
  task's call spans instead of re-parsing its file.** Two costs dominated a
  warm `mt ls`, and neither was the query. `TaskCache::deps_unchanged` read and
  SHA-1'd every project-local file an entry imported, for every entry: a
  backlog whose tasks all import one 30 KB prelude hashed that prelude 1129
  times, 56% of the command's instructions. The cache now memoizes a
  dependency's content hash for the length of one load, and an entry names each
  dependency once. `assemble_task` also ran `TaskCallSpans::parse` on every
  cache hit, a full Typst parse of the file to find its `task.with(…)` call,
  for 24% more. The spans are a pure function of the bytes the entry is keyed
  by, so the entry stores them and a hit replays them. The warm path then runs
  on one thread per core instead of one, and `hex` renders a digest with a
  digit lookup rather than a `write!` per byte. On this repository's own backlog
  `mt ls` falls from 262 ms to 100 ms, and the 2000-task fixture from 170 ms to
  83 ms. The cache entry format is version 5, so the first run after upgrading
  re-evaluates every file.
- **The default sort resolves each task's key once, not once per comparison.**
  `default_order_with` built its comparator from `priority_value`, which
  re-parsed a framework's score formula through `evalexpr` on every comparison:
  a 2000-task sort parsed the same formula about 44,000 times. The sort
  resolves one key per task and orders the keys, and `Framework` keeps the
  parsed tree in a `ParsedFormula`, so a formula parses once per framework.
  `sort/default/2000` falls from 1.176 G instructions to 18.3 M. The filter
  resolves a priority per task as well, and `filter/match/2000` falls from
  81.2 M to 32.1 M. Both ceilings in
  `crates/mindtape/benches/instructions.rs` drop with them. `Framework` and
  `Category` each carry a private cache field, so a struct literal built by
  hand no longer compiles. Serde fills the field.
- **Every clone the dry gate tolerates carries a reason.** `just lint dry`
  fails on a baseline fingerprint that `.config/jscpd-baseline-reasons.json`
  does not explain, and on a reason whose fingerprint left the baseline. The
  file holds one sentence per tolerated clone, naming its shape and why no
  helper removes it, or why the match is a coincidence. A clone whose
  extraction is a separate task says so. `just lint dry-baseline` re-mints the
  baseline and refuses a fingerprint with no reason, so a new clone cannot
  enter the baseline silently.
- **Six source duplicates are gone.** `mt set` calls `mt add`'s `field_op`,
  `retire_plan` calls `dest_rel`, `target_stem` calls `normalize_link`,
  `cmp_num_desc` calls `cmp_num_asc`, and `read_dir_paths` and `cell_from`
  hold the loops and matches they replace. The dry baseline drops the seven
  fingerprints they held.
- **Short repeats gate on jscpd's own baseline.** `just lint repeats` runs
  jscpd over `crates/` at a 15-token floor and fails on a group whose
  extraction would remove 100 tokens or more and whose pairs the baseline
  lacks. `.config/jscpd-repeats-baseline.json` holds jscpd's own
  fingerprints, and `.config/jscpd-repeats-reasons.json` holds one reason per
  tolerated group, so a repeat the gate lets through is an explained false
  positive, never debt. `just lint repeats-baseline` re-mints the baseline and
  refuses a group with no reason. The `repeats` arm of `just ask-refactoring`
  is gone: `just check` reports the same snippets once, and a new one fails
  the tree.
- **The `mt ls` footer leads with its count.** The line under the table reads
  `19 of 1076 tasks · default view (!terminal && (miss(start) || start <= now()))`.
  `mt @set ls` reads `3 of 3 tasks in 2 projects · your filter`. The source
  parts keep their order after the count, and `1 broken` stays last. A narrow
  terminal wraps the filter and leaves the count on the line the table ends on.
  `mt ls --json` keeps its envelope.
- **The goal check has no `x-goals` exemption.** `give-every-goal-verdict` and
  the content and unique `Goals` rules run on every open task, and the
  `warn-on-x-goals-on-open-tasks` rule is gone. A reopened legacy task moves
  its goals into `== Goals`; closed history keeps `x-goals` as data. The
  old-name goal aliases retire from `truth/goal-calls.typ`.
- **`mt allow` prints its table under an `allowed` line.** The commands it
  records now carry the gate or editor kind and, for a hook, its label, so the
  listing and the record read alike.
- **A rule's `severity` defaults to `error`.** A `[[tasks.rules]]` or
  `[[commits.rules]]` entry that names no level now refuses the write, like one
  that says `error`. A project that wants an advisory rule writes
  `severity = "warn"`: the rule reports and the command succeeds. A project
  that relied on the old default fixes it with one line per rule, as
  `examples/rules` does for its one advisory title rule.
- **Word asserts share one `words` table.** `{ min-words = N }` and
  `{ max-words = N }` become `{ words = { min = N, max = M } }`, and `count`
  picks what the bound counts: `all` (the default), `prose` (fenced code
  dropped) or `text` (inline code masked too). `[tasks.body.content] words =
  { count = "prose" }` sets the unit once for every rule that omits it, while
  a bound stays on the rule. The tasks and dogfood packs use the new spelling,
  and this repo counts prose for its four caps.
- **The `mt ls` footer names the filter it applied.** A view or a narrowing
  `[[ls.rules]]` entry shows its filter, or the view's `description` when it
  has one, as in
  `2 of 1013 tasks · default view (!terminal && (miss(start) || start <= now()))`.
  A filter you typed still reads `your filter`, and the line wraps at the
  terminal width. `--json` keeps `applied.facets.filter.value` unchanged.
- **`mt add --list` retires in favor of `mt templates`.** The flag is hidden
  from `mt add --help` and prints the `mt templates` listing plus a
  `note: use mt templates` on stderr. The next minor removes it. `--template`'s
  help and the unknown-template error point at the listing too, and the shell
  completion keeps reading the library template list.
- **Goal verdicts are written one per line again.** The task corpus and the
  templates no longer call `verdicts`; the helper stays exported for now and
  will be deprecated in a later release.

### Removed

- The current Typst package no longer exports `depends-on`, `parent`,
  `recurred-from`, `supersedes`, `duplicates` or `related`. Use
  `edge("parent", "other.typ")` or define a shortcut in your project prelude.
  `mt link` and `mt recur` now write `edge` calls.

- **`mt rm`'s four strategies and the `[retire]` table.** `mt rm` has one
  behavior now. It mints a `swh:1:rev` SWHID for a task git can recover,
  repoints every inbound edge onto it, and deletes the file. A task git cannot
  recover (untracked, carrying uncommitted changes, or outside the repository)
  loses its inbound edges instead, and the file still goes. `[rm] strategy` and
  `[retire]` leave the config, and a config that keeps either fails to load
  with an unknown key. `[rm] default-filter` stays. The `RmStrategy` and
  `RetireConfig` types leave the library, and
  `schema/output/config-show/13.schema.json` drops both keys while
  `config-show/12` stays for the shape it printed before.

- **The core `due` field.** A project declares `x-due` in
  `[tasks.fields.x-due]` with `type = "date"` instead. `mt ls`, `mt set`,
  `mt add --set` and `mt import` read the declared field; `--due` refuses with
  a hint to `--set x-due=<YYYY-MM-DD>`, and a filter, a `--sort`, a
  `--columns`, a hook and an import map each name the replacement. A terminal
  task keeps `due:` through `[tasks.retired]`, and an open one migrates. The
  prelude drops the argument at 0.10.0, and 0.9.0 stays readable. `[ls]
  overdue-color` goes with it: the declared field's `display` rule colors the
  cell, and `[tasks.recur] due-field` names the field `mt recur` shifts.

- **The core `priority` field.** A project declares `x-priority` in
  `[tasks.fields.x-priority]` and scores it with a `[[tasks.collectors]]`
  entry; `mindtape:ice`, `mindtape:rice`, `mindtape:wsjf`,
  `mindtape:eisenhower` and `mindtape:moscow` each ship one. `mt ls`, `mt set`,
  `mt add --set` and `mt import` read the record and the collector's
  `derived.priority`; `--priority` refuses with a hint to
  `--set x-priority.impact=`, and a filter, a `--sort`, a `--columns`, a hook
  and an import map each name the replacement. A terminal task keeps
  `priority:` through `[tasks.retired]`, and an open one migrates. The prelude
  drops the argument, `ice()` and `rice()` at 0.9.0, and 0.8.0 stays readable.
  The `[tasks.priority]` table, its bands, its framework registry and the
  `model::numeric` and `framework` modules go with it.

- **The core `difficulty` field.** A project declares `x-difficulty` in
  `[tasks.fields.x-difficulty]` instead, and `mindtape:budget` ships the 0..9
  integer, its `required = "!terminal"` rule and the junior/mid/senior/staff
  labels. `mt ls`, `mt set`, `mt add --set` and `mt import` read the declared
  field; `--difficulty` refuses with a hint to `--set x-difficulty=`. A
  terminal task keeps `difficulty:` through `[tasks.retired]`, and an open one
  migrates. The prelude drops the argument at 0.8.0, and 0.7.0 stays readable.

- **The `[[actors]]` and `[[roles]]` registry.** A project's own vocabulary
  lives in `[dicts.<name>]`: `x-assignee` reads `@dicts.actors`, and
  `has(x-assignee.roles, "maintainer")` reads a role property. A config that
  still declares either array is refused by `mt config show --resolved` with
  the file, the line, the unknown key and the dictionary spelling, and `mt ls`
  refuses it too. The core carries no `Actor`, `ActorKind`, `Role` or
  `roles_of`. `schema/output/config-show/7.schema.json` drops both keys, and
  `config-show/6` stays for the shape it printed before.

- **The `role` filter field.** Read a dictionary item's property through the
  field instead: `has(x-assignee.roles, "maintainer")` replaces
  `role == "maintainer"`. A filter that names `role` fails with that hint, and
  no `has_role()` function replaces it.

- **`mt add --kind` and the `mt templates` kind column retire.** A field the
  project declares is the only spelling now, so `mt add --set x-kind=fix`
  files the value and `mt templates` lists each template's name, slot count
  and default. `schema/output/templates/2.schema.json` drops `kind`, and
  `templates/1` stays for the shape the listing printed before.

- **`[tasks.fields.<name>] multiple`.** `type = ["string"]` declares a list, in
  the vocabulary `returns` already used, and there is no alias. A config that
  still writes `multiple` fails load with a message naming the replacement,
  rather than serde's bare unknown-field error.

- **`mt explain` and its listings retire.** `mt config show --resolved` prints
  every key the project sets, `mt templates` the templates `mt add` files from,
  `mt allow --status` the commands the config runs, and `mt dicts` the
  dictionaries. `mt config show --json --resolved` carries every key, so
  `contrib/jq/reports/essentials.jq` prints the project's shape from the config
  rather than a second shape of it, each rule with the moments it fires at.
  `mt explain` now names those commands, and its six JSON outputs leave
  `schema/output/` with the page and the reference that documented them.
- **A commit state no longer resolves a symlinked task file.** `StateTree`
  drops every `120000` entry before the loader sees it, so the loader's
  symlink resolution, its `links` vector and its `TaskSource` enum never ran.
  One path loads a state's task files now: a task file's identity is its blob
  id, and a symlinked task file is not a source, as it already was.

### Fixed

- **A whole float reads as an `integer`, and a record refusal points at the
  leaf.** JSON Schema `integer` matches any number with a zero fractional part.
  The shape check matched `HVal::Int` alone, and `type = "integer"` refused
  `3.0` while the compiled validator accepted it. `Atom::Int` takes a finite
  float with a zero fractional part, and `Atom::Number` keeps every float. A
  value of the right kind with a leaf of the wrong type reported the whole
  value, because the shape check answered before the validator ran. The refusal
  descends to the leaf the validator names: `x-meta.a: takes a string, got 1`
  rather than `x-meta: takes a record, got ("a": 1)`. A list entry reads
  `x-tags[1]`, and a leaf two records deep reads `x-plan.product.effect`.

- **A `$ref` to a list reads as a list.** `example_source`, `cardinality` and
  `allowed_answers` matched the `Shape` variant directly, so a `Ref` fell to
  the scalar arm. `mt check` then refused a value the same schema written
  inline accepts, and told the reader ``did you mean 2026-01-01?`` about the
  value `2026-01-01`. Each read now goes through `resolved()`.

- **A union's own `enum` decides.** `allowed` read the entry type, which for a
  union is its scalar branch, so a union-level `enum` narrower than the
  branch's never reached the reader and `mt check` accepted a value the schema
  refuses. `listed` reads the union's own set first.

- **A record's schema closes the record, and its literal refusals name
  `type.properties`.** `to_schema()` wrote no `additionalProperties` for a
  closed record, so the compiled validator left the record open while the shape
  check closed it. It now writes `additionalProperties = false`. A record
  field's `default` pointed at `[tasks.fields.<name>.fields.<leaf>]`, a table
  `mt` refuses with `unknown field 'fields'`; it now names `type.properties`. A
  literal on a union with no scalar branch says `mt` doesn't support it yet
  instead of pointing at a record's leaves, and a record where a literal
  belongs draws a sentence rather than a serde variant name.

- **A union field is writable, and its refusal names the leaf.** `mt set` read a
  union as a record, so `mt set a x-goals=neutral` said the field was a hand
  edit, and `mt add` gave a union of an `integer` and a record a `string` slot.
  `shape_of` now answers a union from its first branch that has a shape, and
  `slot_kind` follows the scalar branch. A `oneOf` or `anyOf` failure reports at
  the value, so a leaf `enum` miss lost its path; the validator now answers with
  the deepest branch error, and the refusal names the leaf.
- **A choice slot keeps each value's own type.** `SlotSpec.choices` held
  strings, so `render_choice` quoted every value: a `number` field's `enum`
  filed `"3"`, and the type check then refused it. A choice now carries the
  literal the template wrote, and a fill writes the matched one, so
  `choices: (1, 2, 3)` files `3`. `discover_slots` reads each entry as a
  literal, and `FillError::BadChoice` lists the choices as written.
- **A non-string field's `enum` becomes a choice.** `mt add` put a `number`,
  `bool` or `date` field's allowed values in the slot's prompt, because a
  choice would have quoted them. `field_slot` now offers a real choice, and
  `inherit_field_choices` makes a template's own slot one too, so the prompt
  lists `1, 2, 3` and a value outside the set refuses before the write.
  `examples/typed-choice/` proves it.
- **A misspelled schema keyword draws the nearest name.** `schema_subset::refusal`
  computed the nearest allowed keyword, and the config error dropped it: a
  field's `type` written `minimun = 1` drew an unknown-keyword refusal with no
  candidate. `Shape::deserialize` now folds the nearest name into the serde
  message, as it already folded the next step. The refusal's enumeration became
  that next step. The nearest name takes its place on the one line a config
  error holds, and a far miss keeps the enumeration.
- **A field's `type` reads `enum` the way JSON Schema reads it.** `mt` dropped
  the top-level `enum` before compiling the validator, and read it itself as
  "every entry is in the set". A list written `items = "string", enum = [...]`
  then accepted `("web-1", "web-2")`, which the standard refuses, and
  `mt check` accepted a record outside its `enum`. The validator compiles the
  whole schema, and `mt check` renders its refusal in `mt`'s voice. A list's
  per-entry allowed values come from `items.enum`, and its own `enum`
  constrains the whole array.
- **A `$schema` other than draft 2020-12 is refused at config load.** The
  keyword rode along as an annotation, so a `type` naming draft-07 compiled
  silently and the subset's own dialect went unstated. An unknown URL drew the
  validator's message about a registry and a fetch. `walk` now reads `$schema`
  before it carries the keyword, and refuses any value but
  `https://json-schema.org/draft/2020-12/schema`, naming the dialect it found
  and the URI to write. The check runs at every position `walk` reaches, so a
  `$schema` inside `properties` or `items` earns the same refusal at its own
  JSON pointer.
- **A field written `none` reads as unset on every surface.** `mt check` passed a
  required `x-<ns>` field written `none`, and `has()` called it present, while
  every comparison read it as missing. `fields::walk` now answers `None` for a
  `none` leaf. `required` fires on it, `has()` is false, and `miss()` agrees
  with both. A dotted path into a record reads its leaf the same way.
- **An unsupported keyword in a field's `type` draws its own workaround.** Every
  keyword outside the subset drew one hint, `a value takes one shape, so write
  type and properties instead`, which cannot express a union: `oneOf` earned it
  too. The refusal now names the keyword's own workaround, so `oneOf` points at
  `type = ["string","object"]` with `properties` and a `[[tasks.rules]]` check,
  and a misspelling draws the nearest allowed name. `$ref` and `$defs` leave the
  subset until `carry-a-ref-in-a-field-type` lands, and their refusal names that
  task. `$id`, `$anchor` and `$dynamicRef` name that task too, rather than the
  `$ref` the subset refuses. One allowlist now covers every keyword a `type` may
  spell.

- **An undeclared `derived.<name>` in a stored filter prints once.** The
  derived check and the dry run both reported it, so `mt check` printed the
  line carrying the file, the line and the nearest declared collector, then a
  second `unknown field in filter: derived.nope` that had lost its place.
  The dry run now drops that one error, so `tasks.rules[].assert`,
  `tasks.rules[].when`, `required`, `values-when`, `on.flip[].when` and
  `on.rm[].when` each report it once. An `[[on.add]]` `when` keeps its own
  report, because no other check covers that position.

- **One list of stored filters serves the warning channel and the `derived`
  check.** Two enumerations disagreed: `warnings::filters` read
  `[[tasks.rules]]`, `views`, `[[ls.rules]]`, `[[on.flip]]`, `[[on.rm]]` and the
  required-field filters, and `unknown_derived_refs` read the body rules,
  `views`, `[[ls.rules]]` and `[rm] default-filter`. A body rule's `when` never
  reached the warning channel, so a misspelled `x-` name there passed silently,
  and the derived check missed `[[tasks.rules]]`, `[[on.flip]]`, `[[on.rm]]`,
  `required` and `values-when`. `unknown_derived_refs` now reads the one list,
  which gains both body rule arrays and `[rm] default-filter`, so a filter in
  any stored position fails on an undeclared `derived.<name>` and names the
  nearest declared collector.

- **`mt set --help` says what one item of a list field is.** A `type =
  ["date"]` field read `(as a list)`, and `mt set <task>
  x-ship=2026-5-5,2026-6-6` failed as a date. The annotation states the
  element type: the field reads `(as a YYYY-MM-DD date, one at a time)`, and a
  list of text keeps `(as a list)`.

- **A dotted column on a core field names the column list, not a table that
  cannot exist.** `mt ls --columns estimate.foo` said `declare
  [tasks.fields.estimate] first`, and that declaration is refused:
  `[tasks.fields]` takes `kind` and `x-<ns>` names alone, and `estimate` is
  configured in `[tasks.estimate]`. The undeclared-root hint now fires only for
  an `x-` root, so a dotted path on any other root gets the column
  enumeration, which is the list of names that work.

- **Every problem of a config that fails a check keeps its hint.** A config
  with two problems printed the first one's hints and folded the rest into
  `note:` lines, because `Problem::join` kept only the first problem's unknown
  name and next step. A project that declared a bad column name and a filter
  path its type lacks read `did you mean x-machine?` and never learned that
  `x-points` is declared `type = number`. Each problem is now its own `error:`
  line with the hints that belong to it, and the first carries the file and
  line, so one run shows every next step. `ConfigError::Invalid` carries the
  problems rather than one joined message, and `Problem::join` keeps each
  part's own unknown name and hint.

- **A column the renderer cannot fill is refused at the name.** Two names
  passed the column validator and printed an empty cell. `[tasks.fields.kind]`
  narrows a core field, and `is_column` resolved the name through the declared
  type, but the `x-` cell renderer reads `task.extras`, which never holds a
  core field: `mt ls --columns slug#,kind` printed a blank `KIND` column. A
  declared core field is no column, and the refusal offers the column
  vocabulary. A list of records had no column spelling at all, because
  `ValueType::field` does not descend into a list, and its refusal named a leaf
  that was refused too: `--columns x-records` said `name a leaf, such as
  x-records.a`, and `x-records.a` failed. The leaf hint fires only when a leaf
  of the type is a column, so a record root names one that works, and a list of
  records says it has no column and points at a filter or a sort.
- **A column list offers only names the validator accepts.** `mt ls --columns
  x-nope` listed every declared `x-` field, record roots included, while
  `is_column` refused a record root, so picking one from the list earned a
  second refusal. The enumeration now filters through the same validator. A
  list of records is refused beside a record root, because its cell would be
  blank too, and its refusal says the type has no column. The config page says
  a dotted column's `when` decides whether it renders, not whether it exists,
  so the column needs naming in `--columns`, `[ls] columns-order`, a view or a
  rule.

- **`mt add` and `mt set` render a field the same way.** `mt add` read a
  declared field's current value back through a second renderer, so the two
  commands spelled one value two ways: `mt set` wrote `x-points: 3` and `mt add`
  wrote `x-points: 3.0`, and a `type = ["date"]` list landed as
  `("2026-3-3",)`, a string where the config declares a date. Both now render
  through one function, so a whole number reads `3` and a date
  `on(2026, 3, 3)`. `mt add --describe` shows `e.g. ("max", "ana")` instead of
  a trailing comma and space, `mt set --help` says what a `bool`, a `date` and
  a list field take, `mt add`'s unknown-key hint names `mt set --help`, which
  lists the fields, and an `x-` column drops a list item it cannot render
  rather than leaving its separator behind.
- **A `["number"]` list field is writable.** The list shape carried no element
  type, so `mt set <task> x-scores=4` on a `type = ["number"]` field rendered
  `("4",)` and `mt check` refused it, `+=` dropped the numbers the task already
  held, and `mt add -f` filed strings. The shape now carries the element atom,
  so each item renders as its own literal. `type = ["path"]` is refused beside
  `type = "path"`, a dotted path on a scalar root earns a leaf refusal rather
  than a record one, `mt help set` lists the project's fields, a filter on a
  path the declared type lacks prints its hint, and an empty record type spells
  `{}`.
- **The dry gate refuses a baseline another jscpd minted.** jscpd's
  fingerprints move between its own releases: 5.4.3 dropped 161 that 5.4.1
  found in the same tree, and `just lint dry` reported them as new clones.
  Each baseline now records the version that minted it in a `jscpd` key, and
  `just lint dry` and `just lint repeats` name both versions and stop before
  the detector runs. `just lint dry-baseline` and `just lint repeats-baseline`
  stamp the running version after jscpd writes, and the merge driver carries
  the key through a merge.
- **`mt config show --resolved` prints a pack's paths as they resolve.** A
  rule's `check.typst`, a collector's `query.typst` and a dictionary's `path`
  load from the pack's own directory, and the resolved view printed the
  declared text, so writing that output back as a config re-pointed each one
  at the project root. The view now prints the file each resolves to, relative
  to the project root, and the round-trip test's fixture declares one. The
  collected view still prints the layer text.
- **`just skill-drift` fails only on a copy this checkout installed.** The
  `.mindtape-source-hash` stamp `just install` writes into each installed skill
  now holds two lines: the hash of the `skills/<name>` source, then the
  absolute path of the checkout that copied it. The gate compares the hash only
  when that path is the checkout it runs in, and otherwise names the owning
  checkout and passes, so a sibling worktree's install no longer fails every
  other worktree. A copy with no stamp, or with a one-line stamp from an
  install that doesn't record a checkout, still fails as unverified: run
  `just install` once to migrate it.
- **A flip refreshes what its own write staled.** An `[[on.flip]]` hook takes an
  `after` list of actions that run once the batch's writes have landed, once per
  `mt flip` whose batch landed a task the hook's `when` matched, after the
  batch's revalidation. They cannot refuse the flip: `gate` is a config error
  there, and a command that exits non-zero prints its output and a warning while
  the flip still exits zero. An after command sees `MINDTAPE_TASK_STATUS` and
  `MINDTAPE_FLIP_TASKS`, names no single task, and waits for `mt allow` like
  every other `run`. This repository's `refresh-the-task-arms` hook runs
  `just mmz mt-check` and `just mmz docs::vale-tasks` on a terminal flip, so the
  close commit finds both untagged task arms fresh instead of re-running them
  past the pre-commit budget.
- **A task whose only work is a record edit starts and closes in its commit.**
  A task-scope commit rule reads `records_other`, true when the commit changes
  a task file other than the one the rule runs for. The `mindtape:tasks`
  pack's `flip-task-with-its-work` uses it, so a one-line correction to
  another task's record carries the task that made it. A task with no work at
  all still needs `kind: "decision"` or `kind: "milestone"`, and the refusal
  names both.
- **A `markers` check no longer reports a task-field read.** The reserved
  `markers` check input is not a task field, so the read set a violation
  carries leaves it out instead of naming it. A rule over `markers` keeps the
  names its `when` and `assert` read, and the `mt add` template hint and the
  pre-write consumers keep the behavior they had.
- **A project module cannot shadow the core helpers in a rebuilt task.** The
  emitter writes the `[tasks] emit-imports` wildcards before the prelude
  import, so the prelude wins a name collision and a project module exporting
  `task` or `status` no longer silently replaces it. A project with no entry
  writes the same file as before.
- **`emit-imports` refuses a path that resolves outside the project.** The
  check stripped one leading `/` and joined the rest under the root, so a `//`
  path left an absolute remainder that resolved elsewhere while the emitter
  wrote the untouched string. Every component after the one leading slash must
  now be a plain name, so a `//` entry, a `..` climb and a `.` segment are each
  refused, and the existence check joins the same path the emitter writes.
- **A commit state no longer replays markers from a changed project module.**
  The loader's reuse key held a task's source blob, config and packages, not
  the modules its Typst source imports, so a source-identical task in a later
  state could carry the markers an older module produced. Each reused task now
  also checks the project files its harvest read, hashed the way the content
  cache hashes its own dependencies, and the working-tree seed takes the same
  list from the cache entry the working load wrote.
- **A write sees the body markers a task emits.** `mt add`, `mt import`,
  `mt link`, `mt recur`, `mt set` and the `mt check --commits` state loader now
  validate a candidate against the same marker list `mt check` reads, so a
  `field = "markers"` rule no longer refuses a valid write. The candidate door
  harvests once, keeps the `mindtape.task` marker and every other marker in
  document order, and builds the task from both, the way a load does. The list
  lives in memory for the check; no cache or output changes.
- **A failed hook action says what happened to the write.** The advice a
  failing `run` prints now matches its path: a gate keeps its refusal, while a
  `run` without `gate` says the write goes ahead and asks you to run the
  command yourself. The non-gating `[[on.flip]]` warning no longer offers
  `--force` for a write it does not block.
- **`mt add --edit` re-opens the buffer when a rule refuses the filled task.**
  A rule breach now comes back in the same editor with every breach as a `#`
  comment above the values, so the answers survive a rejection instead of being
  parked and lost. An editor that saves the same buffer again ends the loop and
  parks the task, naming the file it kept.
- **`mt add --edit` keeps the buffer when the fill refuses it.** A buffer that
  isn't a YAML mapping, a value the slot's kind refuses, or a key the template
  doesn't declare re-opens in the same editor with the error as a `#` comment
  above the values, so the answers survive a typo instead of starting over from
  the scaffold. An editor that exits non-zero ends the loop and keeps the
  buffer, naming the file it kept.
- **A template no longer warns about its `task.with` call.** A file under a
  `[templates] dirs` entry is a template, not a task saved in the wrong place,
  so `mt ls` stops printing `task.with` call in a reserved path` for it. A
  `.typ` file with a `task.with` call directly under `.mindtape` or `.git`
  still warns, because no root can load it.

## [0.6.0] - 2026-11-12

### Upgrading from 0.5

- Not every `.typ` file under a `[[tasks.roots]]` entry is a task. A file in a
  `[templates] dirs` entry, under a `.mindtape` or `.git` component, or at a
  symlink is not a task source. A project with `path = "."` stops listing
  `.mindtape/templates/task.typ`; check that each `.typ` file you mean as a
  task sits outside those paths.
- Discovery asks Git: tracked files and untracked files Git does not ignore
  are visible. An untracked file under an ignore rule is not a task, so
  `mt ls` and `mt check` leave it out; track it with `git add -f` to restore
  it. A tracked file under an ignore rule stays visible.
- A symlinked task file is not a task source. Replace the link with the file
  it points at, or move the task to a regular file.
- An ignored task root lists only its tracked files. `mt` warns once; unignore
  the root to load its untracked files.
- Outside a Git work tree, discovery keeps the filesystem walk, with the same
  reserved-name and template-dir rules and no directory symlinks.
- `mt add`, `mt import` and `mt recur` refuse a destination the loader would
  not read back, including a new file under an ignore rule. Choose another
  `--dir`, move the task, or unignore its path.
- Commit classification reads each state's own config and task files, so
  `tasks_only` and task refs see the index under `mt check --commit-msg` and
  each commit's tree under `mt check --commits`.
- `mt fix` scans the visible task sources and template dirs by default, and
  every Git-visible `.typ` file with `--all`. An untracked ignored file is in
  neither scope, and a tracked ignored task is in both.

### Added

- **`[[on.add]]` fills a new task and chooses its directory.** An action sets
  a writable field, appends to a list field, derives a value with a project
  Typst function, or sets `dir`, a project-root-relative path template. Hooks
  merge by name across layers and packs, `when` reads the draft as earlier
  hooks left it, `template == "name"`/`from_template("name")` test the chosen
  template, and `old("field")` reads the pre-hook value. An explicit `=`
  value, a positional title or an `--edit` change wins over a hook `set`;
  `--no-hooks` skips the list. A `when` cannot read the draft's identity or place (`id`,
  `path`, `dir`, `depth`, the graph fields), which the add has not chosen yet.
  `mt explain add` lists the hooks in effect and their origin.
- **`mt add --dir` names one destination.** A relative path resolves from the
  project root, so the same command lands in the same place from any
  subdirectory. `--into` and `--to` are removed, and `mt import` takes `--dir`
  too.
- **Every scalar writable field but the title has a direct `mt add` flag.**
  `--priority`, `--difficulty`, `--kind`, `--assignee`, `--due` and `--start`
  are aliases for `--set`, and `mt add` refuses a field named by both.
- **`starts_with("text", field)` matches a case-insensitive prefix**, and
  `dir` is a filter/sort field holding the folder part of `path`. A template
  check ignores rules that read `path` or `dir`.
- **`mt add --set` writes a field the template never declared**, and a list
  `+=` appends to the slot's default or the explicit base. A positional `+tag`
  is that base too, so a later `--set tags=…` replaces it and a repeated
  `+=` does not add the same tag twice.

### Changed

- **Templates, reserved paths and symlinks are not task sources.** The
  loader, commit states and `mt fix` apply one path policy: a regular `.typ`
  file under a `[[tasks.roots]]` entry, outside every `.mindtape` or `.git`
  component and `[templates] dirs` entry. A root-`.` project stops listing
  `.mindtape/templates/task.typ`, and a commit of template files alone is not
  task-only. A markerless `.typ` under a root still counts; a symlink does
  not.
- **Git-ignored untracked files are not scanned.** Discovery lists tracked
  files and untracked files Git does not ignore. An untracked ignored `.typ`
  file is not a task, while a tracked file under an ignore rule stays one.
- **A symlinked task file is not a source.** The policy reads the kind of the
  entry, so a link is not a task even when it points at a regular `.typ`
  file, and no scan follows a directory symlink.
- **An ignored root shows only its tracked files.** The load warns once, and
  an untracked file under the root stays invisible until the root is
  unignored.
- **A non-Git project keeps the policy walk.** A root outside a work tree, or
  a machine without `git`, walks the filesystem with the same reserved-name
  and template-dir skips and no directory symlinks.
- **Write commands refuse an invisible destination.** `mt add`, `mt import`
  and `mt recur` refuse a template path, a reserved `.mindtape` or `.git`
  path, a destination that is itself a symlink, and a new file under an
  ignore rule.
- **Commit classification uses each state's config.** `tasks_only`, the task
  refs and the task scope read the index's config and task files under
  `mt check --commit-msg`, and each commit's own under `mt check --commits`.
- **`mt fix` scopes follow visible sources.** The default scope is the visible
  task sources plus every in-project template dir. `--all` is every
  Git-visible `.typ` file. An untracked ignored file is in neither scope, and
  a tracked ignored task is in both.

### Fixed

- **`touches()` answers for the task set it read.** A task-scope commit rule
  that compares `head(touches("src/x.rs"))` with `staged(touches("src/x.rs"))`
  now gets each state's own answer, whichever state the expression reads
  first. Before, the second state reused the first state's cached answer.
- **An add hook cannot read an answer the filed set supplies.** A `when` now
  refuses `ready()`, `blocked()` and `count(...)` as well as the bare fields,
  and `old()` refuses the same unsafe fields (`file`, `depth`, `topo`, the
  graph counts, derived tags and `derived.<name>` records) instead of reading
  the synthetic draft.
- **A core-field flag or token fills a template's aliased slot.** With
  `kind: slot("type")`, `--kind fix` and `--set kind=fix` fill `type` instead of
  replacing the slot, and a flag plus `--set type=…` is the same-field-twice
  refusal. A positional title fills an aliased title slot and still names the
  file.
- **A static hook `dir` rejects empty, `.` and `..` components at config
  load**, matching a derived dir's add-time rule. `mt add --describe` prints
  its slots and hooks under separate headings.

## [0.5.0] - 2026-11-08

### Upgrading from 0.4

- The four policy listings moved under `mt explain`: `mt rules`, `mt tags`,
  `mt views` and `mt dicts` are gone, with no aliases. Put the listing after
  `explain`: `mt explain rules`.
- JSON consumers read `$schema` instead of `schema_version`. The collection
  outputs under Changed also wrap their payload under one named key; that
  entry names each key.
- Every shipped and project rule now has a name that says what it checks.
  Rename `disable` entries, same-name overrides and `pack-rule` references with
  the map under Changed.
- The `mindtape` library no longer exports `SCHEMA_VERSION`. Read the `$schema`
  URL of an output, or `schema/output/task/1.schema.json` for one record.
- New tasks pin the prelude at `0.4.0`. `0.2.0` and `0.3.0` still load from the
  snapshots built into `mt`; run `mt fix` to move an older unsupported pin.

### Added

- **`mt add --json` prints the same report as `--format json`.** The report is
  a flat object led by `$schema`, which names
  `schema/output/add/1.schema.json`, then `outcome`, `path` and `slug`. `--json`
  wins when both flags are given, and `--format path`/`path0` still print a bare
  path.
- **A collector can count code shape.** `query = { ast_grep = { language,
  pattern, glob } }` runs the shared query engine and publishes each matching
  file as a `["path"]` field, so a rule reads
  `count_paths(derived.<name>, "@source")`. A bad pattern, an unknown language,
  a bad glob or a non-path `returns` fails config load; a query that cannot run
  becomes a `Collector` violation at `derived.<name>`. `mt explain rules` shows
  the `ast-grep` kind and the rules that read it.
- **A collector can call a project Typst function.** `query = { typst,
  function, field }` runs an exported function over the whole task or one field
  and publishes its value as `derived.<name>`. The value is checked against
  `returns`; a missing export fails config load, and an eval error, a panic or a
  wrong-typed value becomes a `Collector` violation at `derived.<name>`. A pack
  collector resolves its module from the pack directory. `mt eval` prints the
  problem and `mt ls --json` carries `collector_problems`.
- **`[[tasks.collectors]]` publish derived task fields.** A collector's `name`
  is the field name, read as `derived.<name>` by filters, `--sort`, `mt eval`
  and `mt ls --json`. A regex query reads a body section and returns
  `["string"]` or `["path"]`; `returns` is a type expression over `bool`,
  `int`, `number`, `string`, `path` and `date`, a one-element list or a
  record. `len(field)` counts any list and `count_paths(field, ...sets)` counts
  distinct normalized paths in a `["path"]` field. Collectors merge by name
  across layers and packs, `disable` drops one, and `mt explain rules` lists
  each one with its origin, kind, type and readers. `mt eval` now loads the
  enclosing project set and fills the task body.
- **`mt add` fills a `links` slot from YAML or JSON.** A template can declare
  `kind: "links"`, and `-f` or `--edit` supplies a list of `{kind, task, note}`
  mappings. The slot renders the same edge dicts the DSL helpers write, an
  empty list files no edges, and `--set` refuses one token with a hint to use
  `-f`.
- **`mt fix` rewrites an unsupported prelude import.** The
  `prelude-import` fixer parses each Typst file and changes only the version
  bytes of an older `@local/mindtape` import this binary no longer reads, so
  every other byte stays as authored. It scans task roots and project template
  dirs by default and the whole tree with `--all`, skips symlinked directories,
  and reports a symlinked file with an edit instead of writing through it.
  `--dry-run` prints every edit, `--list` names the fixers, and `--check`
  exits 1 while an unsupported pin remains, for CI. A supported old pin is
  kept, a newer one is refused with an upgrade hint, and a project-local pin is
  never edited. Any refusal aborts the run before a file changes, and a
  successful write ends with `mt check`.
- **An ast-grep query survives JSON and import.** `mt ls --json` writes the
  canonical query with the `ast-grep` tag and its `language`, `pattern`,
  optional `glob` and read-only `files`, and `mt import` rebuilds the authored
  `ast_grep(...)` call, so an export round trip keeps the shape query.
- **An estimate counts files by their Rust shape.** `ast_grep(language, pattern,
  glob?)` compiles through the shared query engine with the Rust grammar, so
  only `rust` and its alias `rs` are languages in this wave. A file once,
  however many call sites it holds, is the count, and the unit's path set plus
  the optional glob bound the files. A bad pattern or an unknown language is a
  problem, never a panic, and `mt eval` prints the query with its file count.
- **The prelude offers `ast_grep(...)` and ships as `0.4.0`.** The helper
  takes a language, a pattern and an optional glob, keeps the dict tag
  `ast-grep`, and renders a card as `ast-grep rust <pattern> in <glob>`. The
  0.3.0 snapshot stays frozen without the helper.
- **`mt` declares and ships the prelude versions it supports.**
  `PRELUDE_SUPPORTED` lists `0.2.0`, `0.3.0` and `0.4.0`, and each ships as an
  immutable snapshot under `crates/mindtape/src/loader/preludes/<version>/`,
  so either pin loads with no package directory and `mt install` writes both.
  A supported old pin loads silently.
- **An unsupported prelude fails once, and a commit check skips it.**
  An unsupported version such as `0.1.0` fails with one diagnostic naming the
  file, the version and the set, plus a rewrite hint for an older version and
  an upgrade hint for a newer one. `mt check --commits` warns and skips a past
  commit or tip state whose prelude is unsupported, without reporting its
  skipped tasks as missing refs. `mt check --commit-msg` warns the same way and
  skips the `scope = "task"` commit rules when either compared state holds
  one, while its trailer check and `scope = "commit"` rules still run. A
  release archives the outgoing prelude under
  `preludes/<version>/`, adds it to `PRELUDE_SNAPSHOTS` and
  `PRELUDE_SUPPORTED` with a fixture, and bumps `PRELUDE_VERSION` with
  `lib/typst.toml`. A version leaves by deleting its snapshot, table entry and
  fixture.

### Changed

- **Every shipped and project rule name now says what it checks.** The bare
  `mt explain` index reads as a list of checks, without opening a message or
  the pack docs. Behavior, assertions, messages and severities are unchanged.
  Rename every `disable` entry, same-name override and `pack-rule` reference
  with this map. The `dogfood` allowlist and the project's
  `name-task-in-refs-trailer` override are load-bearing: a stale name there
  drops the wrong rule or leaves the pack rule running.

  ```text
  statefulness-tag -> tag-task-stateful-or-stateless
  imperative-title -> start-title-with-verb
  section-allowlist -> allow-only-declared-sections
  environment-for-fix -> require-environment-for-fix
  alternatives-for-design -> require-alternatives-for-design
  source-of-truth-for-docs -> require-source-of-truth-for-docs
  rollback-for-stateful -> require-rollback-for-stateful-change
  environment-only-for-fix -> allow-environment-only-for-fix
  alternatives-only-for-design -> allow-alternatives-only-for-design
  source-of-truth-only-for-docs -> allow-source-of-truth-only-for-docs
  rollback-only-for-stateful -> allow-rollback-only-for-stateful-change
  environment-after-as-is -> put-environment-after-as-is
  to-be-after-as-is -> put-to-be-after-as-is
  source-of-truth-after-to-be -> put-source-of-truth-after-to-be
  changes-after-to-be -> put-changes-after-to-be
  changes-after-source-of-truth -> put-changes-after-source-of-truth
  alternatives-after-changes -> put-alternatives-after-changes
  rollback-after-changes -> put-rollback-after-changes
  out-of-scope-after-changes -> put-out-of-scope-after-changes
  out-of-scope-after-alternatives -> put-out-of-scope-after-alternatives
  out-of-scope-after-rollback -> put-out-of-scope-after-rollback
  one-as-is-section -> keep-one-as-is-section
  one-to-be-section -> keep-one-to-be-section
  one-changes-section -> keep-one-changes-section
  one-out-of-scope-section -> keep-one-out-of-scope-section
  no-subsections -> keep-sections-flat
  as-is-is-numbered-steps -> write-as-is-as-numbered-steps
  as-is-marks-the-defect -> mark-defect-step-with-red
  as-is-has-a-repro -> add-fenced-repro-to-as-is
  to-be-has-green-bullets -> open-to-be-bullet-with-green
  to-be-bullets-all-green -> open-every-to-be-bullet-with-green
  to-be-has-an-example -> add-fenced-example-to-to-be
  changes-name-files -> name-path-in-changes
  changes-bullets-start-with-a-path -> start-every-changes-bullet-with-path
  changes-non-empty -> write-changes-plan
  named-sections-non-empty -> leave-no-listed-section-empty
  as-is-non-empty -> write-as-is-section
  section-word-cap -> cap-every-listed-section-at-120-words
  as-is-word-cap -> cap-as-is-at-120-words
  changes-word-cap -> cap-changes-at-220-words
  show-shape-when-gating -> show-proposed-shape-when-gating
  no-em-dash-pileup -> keep-at-most-one-em-dash-per-paragraph
  no-open-questions -> leave-no-question-open
  work-names-a-task -> name-task-in-refs-trailer
  no-unsquashed-fixup -> squash-every-autosquash-commit
  flip-with-work -> flip-task-with-its-work
  named-tasks-finish-at-the-tip -> finish-named-task-at-tip
  milestone-wip-cap -> keep-one-milestone-in-progress
  leaf-wip-cap -> keep-one-task-in-progress
  judgment-stays-small -> cap-judgment-work-at-max-source-files
  src-budget -> keep-work-inside-changes-plan
  tweak-lands-done -> file-tweak-done
  tweak-stays-one-file -> keep-tweak-to-one-source-file
  changelog-with-product-change -> add-changelog-entry-for-product-change
  refs-task-is-started -> start-named-task-in-its-commit
  stale-wip -> review-stale-task-before-starting
  gates-fresh -> close-only-on-fresh-gate
  goals -> give-every-goal-verdict
  finding-has-surfaced-by -> link-finding-to-what-surfaced-it
  one-dogfood-section -> keep-one-dogfood-section
  dogfood-after-out-of-scope -> put-dogfood-after-out-of-scope
  dogfood-non-empty -> write-dogfood-section
  dogfood-word-cap -> cap-dogfood-at-120-words
  ```
- **`mt install` writes every output schema.** The schema page lists each
  machine output and the URL its `$schema` names, with the installed copy for
  offline editors, and a docs gate fails on a URL whose file is missing. Each
  install refreshes the generated schemas, so a compatible change reaches the
  installed copy without `--force`.
- **`mt ls --json` names its schema and drops `schema_version`.** The first
  key is `$schema`, a URL to
  `schema/output/ls/1.schema.json`, and the committed copy is generated from
  the same Rust types. The new `mt schema` command lists the registered
  outputs, prints one by name, records the goldens with `--write` and fails on
  drift with `--check`. `mt import` now ignores a top-level `schema_version`,
  so an export from an older `mt` still imports. A consumer that read
  `schema_version` must read `$schema` instead.
- **Every object JSON output names its schema and drops `schema_version`.**
  `mt check --json`, `mt @name check --json`, `mt graph --json`,
  `mt preset ls --json`, `mt explain [rules|tags] --json` and
  `mt eval --json` now print `$schema` as their first key, naming a schema
  under `schema/output/`, and their payload keys stay at the top level.
  `mt eval --json` points at its own `eval/1` schema and keeps the task record
  flat. A consumer that read `schema_version` on these outputs must read
  `$schema` instead.
- **Every collection JSON output now leads with `$schema`.** `mt board --json`,
  `mt at --json`, `mt @set ls --json`, `mt packs install --json`,
  `mt add --describe=json`, `mt explain views --json`,
  `mt explain dicts --json` and `mt config show --json` print an object whose
  first key is `$schema` and whose payload moves unchanged under a named key.
  One `jq` segment fixes each reader: `.projects` for `mt board --json` and
  `mt @set ls --json`, `.entries` for `mt at --json`, `.sources` for
  `mt packs install --json`, `.slots` for `mt add --describe=json`, `.views`
  for `mt explain views --json`, `.dicts` for `mt explain dicts --json` and
  `.config` for `mt config show --json`. `mt @set ls --json` also drops the
  `schema_version` its error object carried, and each shape has a recorded
  schema under `schema/output/`. One named view or dictionary prints flat
  under `$schema`.
- **Bare `mt explain` ends on the command to run next.** A blank line sets off
  the `next:` line naming the optional category and JSON flag:
  `mt explain [<rules|tags|views|dicts>] [--json]`.
- **A listing that selects nothing names the way out.** A `mt ls` table with no
  row adds a `hint:` line naming `mt ls ''` for every task and
  `mt explain views` for a saved view.
- **A successful write says how to read the task.** `mt add`'s text report,
  `mt set` and `mt review` end on `next: mt eval <slug>`, carrying the `@name`
  or `-w` that picked the project. `mt add`'s `path`, `path0` and `json`
  formats stay record-only.
- **The four policy listings live under `mt explain`.** Bare `mt explain`
  prints an index of the rules grouped by section, the derived fields, and the
  tags, views and dictionaries with their entry counts. `mt explain rules`,
  `tags`, `views` and `dicts` print one listing unchanged, `--for
  add|flip|commit` still filters the rules and tags, and `--json` keeps each
  listing's keys. The index's JSON is new and carries a `$schema` URL. The
  `mt rules`, `mt tags`, `mt views` and `mt dicts` commands are removed, with
  no aliases, and every hint and doc names the new spelling.
- **The estimate query engine is a shared module.** `Query`, its parse and
  compile step, the git-listed file walk, path-set resolution and the
  per-process tree and match caches live in `crates/mindtape/src/query/`, and
  `estimate_queries` resolves its units through it. `ast-grep-core` and
  `ast-grep-language` are pinned with only the Rust grammar, so a later shape
  query reuses the same engine.
- **`mindtape:budget` sizes a task from its Changes section.** The pack ships
  a `changes` collector that reads the first backticked path on every Changes
  bullet, and both rules read `count_paths(derived.changes, "@source")`.
  `src-budget` gates on `status == "wip"` rather than a filed estimate. The
  pack keeps `[tasks.estimate] units = ["src-files"]`, and the templates drop
  their estimate slot; `.mindtape/config.toml` and `examples/api-service` set
  `required = false`, so no open task needs a backfill. `mindtape:tasks` now
  requires every Changes bullet to open with one backticked path and Changes
  to be non-empty, so an open task with prose-only Changes fails `mt check`
  until it names its paths.

### Fixed

- **A file query outside git names the fix.** The shared query engine's
  "not a git repository" failure now ends with a hint to run `git init` and
  make the project a working tree, so a collector or an estimate in a fresh
  project says how to make the file walk work.
- **`mt explain tags` reads both spellings of a tag call.** A rule that reads
  a tag through `has(tags, "tag")`, or through `has_tag ("tag")` with a space,
  now lists under that tag as `has_tag("tag")` does. The scan parses the rule's
  filter instead of matching its bytes.
- **A commit state loads every task file from its own tree.** `mt check
  --commits` and `--commit-msg` now read each task file a state holds, not
  only the files the state differs at, and build that state's config over the
  embedded, XDG and ancestor-default layers with its own
  `.mindtape/config.toml` on top. An unchanged task file therefore resolves
  `@local` across a pin path or version move, including a root or pin an
  ancestor layer supplies. A symlinked task file follows its target when the
  target is inside the repository, a target change invalidates the reused
  task, and an empty or non-blob target is a state warning rather than a
  failed range. The loader reuses evaluations by resolved source identity and package
  fingerprint, so a range stays fast; `StateSource::differs` is retained but
  now always empty. A repository's first commit reads the empty tree.
- **A flip gate with no message lists in `mt explain`.** `mt explain rules
  --for flip` and `mt explain tags --for flip` now include a `gate = true`
  action that sets no `message`, showing `(no message set)`, while an action
  that neither gates nor carries a message stays out.

## [0.4.0] - 2026-11-02

### Upgrading from 0.3

- The Typst package is `@local/mindtape:0.3.0`. Change every task import;
  `mt install` writes the package, and the binary carries a copy.
- `mindtape:tasks` accepts `AS-IS`, not `Problem`, as the first section.
  Rename it where the pack applies.
- `mt check` skips merge commits by default. Pass `--check-merges` to judge
  one.

### Added

- **A commit trailer accepts external refs.** `[commits] external-refs` lists
  regexes for values that name work outside the backlog, such as `r#45782`.
  A matching value is kept opaque instead of refused as a missing task, and a
  `Refs:` line may list several refs split on commas or whitespace, quoted or
  backslash-escaped when a ref holds one. `touches()` and `scope = "task"`
  rules still read task refs only.
- **`mt tags` lists the tags a project allows and the rules that read them.**
  Each tag shows every rule whose `when` or `assert` names
  `has_tag("<tag>")`, with the message a breach prints. Without `--for`, a tag
  no rule reads shows as an area label. `--for add`, `--for flip` and
  `--for commit` keep only the tags that step's rules read, and `--json`
  carries the same map under `schema_version`.
- **`mindtape:tasks` gates sections by property, not commit type.** `decision`
  joins the kinds and closes in a task-only commit, `Alternatives` follows a
  `feat` or a `decision`, and `AS-IS` carries the numbered-steps and
  defect-marker content rules. A `stateful` task requires one Rollback
  section, and any task without the tag must carry none. The tag-required rule
  and the fenced AS-IS repro and TO-BE example sit behind the pack's
  `statefulness` and `examples` parameters, both off.
- **The Typst package exports the goal verdicts.** `@local/mindtape:0.3.0`
  adds `helps`, `hurts`, `neutral` and `verdicts(given, ..neutral-names)`.
  `verdicts` fills every neutral slot in one call, puts the explicit verdicts
  last so one wins over its slot, and refuses a goal named both ways. Every
  task file imports the package at its new version.

### Fixed

- **`mt check --commits` reads a past tree's package version.** A commit
  state's task files now resolve `@local` packages against that commit's own
  `lib/`, so a range across a prelude bump no longer reads the parent's old
  imports through the working tree's new pin. A local-package pin also serves
  only the version its `typst.toml` declares, falling through to the installed
  copy, or the one built into `mt`.
- **`mt check` holds a template's sample task to an empty working tree.** A
  budget rule such as `changed(...) <= estimate.src-files` no longer warns on a
  built-in or project template, which is no one's work. Every other rule still
  checks the template.

### Changed

- **`mindtape:tasks` refuses a `Problem` heading.** `AS-IS` is the only
  accepted name for the first section, the Environment message says where the
  AS-IS reproduces, and the rules that only named Problem are gone.
- **`mt` folds repeated Typst warnings into one line.** A warning with the
  same message prints once in `mt check`, `mt ls` and a set's report, with its
  hint, its count and the files it sits in; pass `-v` to list every site.
- **`mt check` skips merge commits by default.** A merge joins commits that
  were checked on their own, so `--commit-msg` and `--commits` no longer judge
  its index or first-parent diff. Pass `--check-merges` to check one, and read
  `is_merge` in a commit rule to target or exempt it. `--commits` still reads
  the newest commit's tree for `scope = "tip"` rules, merge or not.

## [0.3.1] - 2026-10-29

### Fixed

- `nix run github:mlavrinenko/mindtape` runs `mt` again.
- `mt` reads the prelude built into it where no package directory holds that
  version, so a CI runner or a fresh clone loads tasks without `mt install`.
  An installed copy still wins.

## [0.3.0] - 2026-10-28

### Upgrading from 0.2

0.3 is a rewrite, so there is no in-place upgrade. Start over like this.

- The binary is `mt` now. `cargo install mindtape-cli` installs it, and the old
  `mindtape` binary can go.
- A task is one Typst file of its own (`#show: task.with(...)`), not a checkbox
  line with an `#id()`. Nothing converts 0.2 files. Refile each open task with
  `mt add`, or as a batch with `mt import`.
- Config lives in each project's `.mindtape/config.toml`, which `mt init` writes.
  The global `~/.config/mindtape/config.toml` is no longer read. Settings you
  share across projects go in `~/.config/mindtape/defaults.toml`.
- The `watch` daemon, its SQLite index and the NixOS module are gone. Every `mt`
  command reads the files directly, so stop the service and delete the index.
- The Typst package is `@local/mindtape:0.2.0`. `mt install` puts it in place.

### Added

#### Task files

- **Task files are checked field by field.** A misspelled field fails with
  Typst's own `unexpected argument: titel`, placed on that argument so an editor
  marks it in the task file. A wrong-typed value reports the position you can
  count to (`tags[1]`, `estimate.days`, `priority.inputs.ease`, `status.date`,
  `recur.on[1]`), the entries that do read survive, and a wrong-typed required
  field is reported once, by its type.
- **The DSL helpers refuse what they would drop.** `depends-on(link("a.typ"))`,
  a second note block or a named argument to an edge helper (`depends-on`,
  `parent`, `recurred-from`, `supersedes`, `duplicates`, `related`, `edge`), a
  non-content note in a status constructor (`wip(2026, 6, 14, "note")`) and a
  positional input to a framework are eval errors naming the helper, not a
  silently empty value.
- **A load failure on a literal `#` in a body says to write `\#`.** Prose like
  `Channel #N` opens Typst code, so every command that warns about load errors
  adds one note pointing at `\#` or a code block.
- **Typst errors carry their place and hints.** `mt check` prints
  `error: tasks/broken.typ:2:3: unexpected argument: titel` and each Typst hint
  as a `hint:` line, and `mt ls` prints the same line as a `warning:`. An error
  inside the prelude names the task file's line that led into it. A Typst
  warning on a file that loads prints as its own `warning:`, cached or not. A
  missing prelude is one error naming `mt install` and
  `[[typst.local-packages]]`, not one per task.
- **`recur` describes a recurring task.** `recur: every(weeks: 1, on: (mon,
  wed, fri), anchor: "due", until: on(2027, 1, 1), count: 10, materialize:
  "spawn")` is the common shape, and `start: on(2026, 6, 1)` picks which weeks
  a multi-week series runs on. `anchor: "completion"` (the default) advances
  from today, and `anchor: "due"` catches up from a stale due date.
  `rrule("FREQ=MONTHLY;BYDAY=1MO")` covers the rest of RFC 5545, anchored on
  `due`, once `[tasks.recur] rrule = true`. Every build expands it, and
  `mt check` quotes a malformed rule.
- **`mt recur X` files the next occurrence.** `spawn` writes a new file, named
  by `[tasks.naming]` or `{slug}-{date}`, with a `recurred-from` edge to the
  one before it, and `mutate` refreshes the file in place. `--dry-run`
  previews, `--force` spawns a second, `--advance N` spawns ahead up to
  `[tasks.recur] max-advance`, and `--skip` moves the series on without filing
  anything. `mt done` keeps `recur` and points at `mt recur`.
- **A parent tracks its children.** Computed fields `children` and `progress`
  (the finished share, shown as `3/5`) filter, sort and render as columns. A
  status that is both `terminal` and `unblocked = true` needs every child
  finished, so `mt flip` names the open ones and `mt check` warns about a parent
  already closed over them.
- **`waits-on` and `[[tasks.waits]]` let a task wait on something outside the
  repo.** A `[[tasks.waits]]` entry names a command, and a task lists
  `checker:id` entries in `waits-on`. `mt` runs the command with `{id}` filled
  in, once per distinct line per call and only for open tasks. Exit 0 frees the
  task, 1 keeps it `blocked`, and anything else blocks it as unknown. `why`
  shows the command's first line, `mt check` refuses an undeclared checker or an
  id a shell could misread, and `mt check --commits` asks each checker once per
  run.
- **A link kind can point outside the backlog.** `[[tasks.links.kinds]] validate`
  takes `local-task-path` (the default), `url`, `git-sha`, `uuid`, `regex` (with
  a sibling `regex = "..."`) or `any`. An external kind skips stem resolution,
  cardinality, cycles and readiness (`blocking` and `acyclic` don't apply) but
  keeps its note rules, and `mt graph` draws its targets as dashed leaves. A
  `swh:` target is a history pointer, not an edge.
- **Status transitions turn the legend into a state machine.** A
  `[[tasks.status]]` entry's `to = [...]` lists the allowed next statuses, and
  with none declared any move goes. `mt flip` refuses an unlisted move and
  names the allowed ones, and `mt check` flags a status the initial one cannot
  reach. `unblocked = true` makes `mt flip` refuse entering a status while a
  blocking target is unfinished, and `mt check` warns about a task already
  there. The `flow` and `gated` presets set it on `wip` and `done`. `--force`
  overrides both.
- **An estimate unit can count the files its queries match.**
  `estimate: (src-files: count(2, grep(`parse_task`, "src/**")))`
  resolves to 2 plus the files that `grep(...)` or `glob(...)` match, each file
  once, among the files git lists. A unit takes `count(...)` once
  `[tasks.estimate.queries]` names the path set its files must fall in, such
  as `src-files = "@source"`, and rules read `estimate.src-files` as the
  resolved number. `mt check` reports a regex that doesn't compile, and a
  count on a unit with no entry.
- **`mt eval` shows where a `count(...)` estimate comes from.** Under the
  table it prints each such unit's total, its manual part and each query with
  the files it matched, so a query that matches nothing shows as `0 files`.
  `--json` carries the same under `estimate_counts`, beside the resolved
  number in `estimate`.
- **A `count(...)` estimate survives `mt ls --json | mt import`.** The
  canonical JSON carries each such unit under `estimate_counts` in its source
  form, and `mt import` writes it back as the `count(...)` it came from, not
  the number it resolved to on the day of the export.

#### Naming tasks

- **A task is named by its stem, its path or its stem hash.** The `slug#`
  column prints the shortest prefix, three characters or more, of a hash of the
  filename stem that no other task shares. It is the same in every listing and
  changes only when `mt mv` renames the stem. An exact stem wins over a hash, an
  ambiguous hash is refused naming each candidate, and a stem two folders share
  names the one beside the base or is refused. A link target spelled `name.typ`
  is a path from the linking file.

#### Commands

- **`mt flip` sets a status without opening the file.** `mt flip <status>
  <task>...` stamps the status dated today, and every legend status is a verb of
  its own, such as `mt wip a` or `mt done a b`, listed by `mt flip --list`. A
  built-in command wins a name clash, with a warning. `-m/--note` sets the note.
  A refused flip prints the way past as a `hint:` and what it waits on as
  `note:` lines, and a batch ends with `error: flipped 1 of 3 tasks; 2 failed`.
- **`mt set <task> <field>=<value>` writes one core field.** It covers `title`,
  `priority` (a number), `difficulty`, `kind`, `assignee`, `tags`, `due`,
  `start` and `waits-on`, with `mt add`'s `=`, `+=` and `@path` tokens. A field
  with a command of its own (`status`, `links`, `reviewed`, `recur`, the stem)
  is refused naming that command, and a framework priority and `estimate` stay
  hand edits.
- **`mt link` writes `links:`.** `mt link <task> <kind> <target>...` upserts one
  edge per target, and `mt link --apply <file>` (`-` for stdin) reads a YAML or
  JSON map of stem to kind to targets, where a target is a task reference or
  `{target, note}`. Re-applying writes nothing, `--replace` makes the map the
  whole edge set (refused over a SWHID history pointer), and `--dry-run` prints
  the plan. A target is written relative to the linking file, one failure
  doesn't stop the rest, and a write that closes a cycle is refused.
- **`mt mv <task> <new-stem>` renames a task and retargets every inbound link.**
  The file moves through `git mv` when git tracks it, each edge keeps its own
  relative prefix, a taken stem is refused, and `--dry-run` prints the plan.
  The new stem is bare, since moving folders changes derived tags.
- **`mt rm` retires finished tasks.** It deletes each target and rewrites every
  surviving link to it into a SWHID tombstone,
  `link("swh:1:rev:<commit>;path=<path>")`, planned in memory before a byte is
  written. It takes several targets, a folder (`mt rm tasks/sw1`) or a filter,
  and with none it applies `[rm] default-filter`. It refuses a dirty tree,
  `--dry-run` previews, `--yes` skips the prompt (needed without a terminal),
  and it commits nothing. A gitless project uses `--strategy retire` or
  `unlink`. A mistyped name reads `error: no task: 'nope'` with the nearest stem.
- **`mt go` opens a task in your editor.** It reads `[go] editor`, then
  `$VISUAL`, then `$EDITOR`, and a `{task}` token places the path.
- **`mt review` stamps `reviewed:` with today's date** on an open task.
- **`mt eval <task>` takes a stem, path or hash.** It loads the project config,
  so `[[typst.local-packages]]` applies, and a path still evaluates a lone file.
- **`mt find TERM…` searches text.** `mt find login bug` runs
  `mt ls 'contains("login") && contains("bug")'`, takes every `mt ls` flag and
  shows the expression in the `applied:` footer.
- **`mt graph [filter]` draws the dependency graph.** Graphviz DOT by default,
  `--format mermaid` for Mermaid, or `--json` with `nodes`, typed `edges` and
  `external` leaves. Nodes are coloured by readiness, a filter scopes the
  subgraph and `--no-terminal` drops closed tasks.
- **`mt import [FILE|-]` files tasks from JSON.** It reads the array or envelope
  `mt ls --json` prints, maps each record onto the project's legend, scales,
  `kind` values, tags and `x-<ns>` fields, names the file from the title, and
  validates the batch as one set. A bad record is skipped and the rest land.
  `--dry-run` previews, `--into`/`--to` pick the destination, `--status` fills
  a missing status, `--map OLD=NEW` renames a foreign one, and
  `--drop-unmapped` drops a tag outside the allow-list. A dry run that skips a
  record ends `error: would file 1 of 2 tasks; 1 failed`, not `filed`.
  A skipped record's report keeps a content rule's detail on an indented
  `note:` line under the breach, as `mt check` prints it.
  `contrib/jq/taskwarrior.jq` and `contrib/jq/github.jq` turn `task export` and
  `gh issue list --json` output into that JSON, with neutral statuses (`todo`,
  `done`, `cancelled`) and the source's own data kept in `x-tw` or `x-gh`.
- **`mt preset save <name>` and `mt preset ls`.** `save` copies the project's
  `.mindtape/config.toml` and `templates/` into a user preset (`--force`
  overwrites), and `ls` lists built-in and user presets, the shadowed ones and
  the default (`--json` too). A preset's `[overlay]` table holds raw config the
  `mt init` wizard can't ask for, merged last.
- **`mt init` composes a config from presets and axis flags.** The built-in
  presets are `todo-done`, `flow` (the default), `personal` and `gated`. Two
  fragments declaring the same array section are an error naming both.
  `--list-presets` names the real preset directory, `--recurrence rrule`
  composes, `--priority ice-strict` adopts the `mindtape:ice` pack, and an
  answer's packs fold into one `extends` array. The scaffolded config opens
  with a `#:schema` line (`--schema URL|PATH` retargets it, `--no-schema`
  drops it).
- **`mt install` installs the prelude, defaults, schema and shell completions.**
  `--no-lib`, `--no-defaults`, `--no-schema` and `--no-completions` skip a part,
  and `--force` overwrites. A package directory that is a symlink, such as one
  pointing at a checkout's `lib/`, stays as it is unless `--force` replaces it.
- **Tab completion asks the live project.** The hooks under
  `~/.config/mindtape/completions/` call `mt` on each press, so `mt flip `
  offers the legend, `mt ls @` the views, `mt add -t` the templates,
  `mt link <task> ` the edge kinds, `mt init --preset ` the presets, every task
  argument its stems, and `mt set ... tags=` the tags. A project that fails to
  load offers nothing, quietly.
- **`mt allow` approves the config's commands before any run.** No
  `[[tasks.waits]]` checker, no `[[on.flip]]` `run` and no `[go] editor` or
  `[add] editor` runs until `mt allow` records a hash of every such line for
  the repository, shared by its worktrees. Until then a wait reads
  `unknown: not allowed`, a gate refuses with `gate not allowed` (`--force`
  waives it), a `run` without `gate` is skipped with a note, `mt go`, the
  `mt ls` picker and `mt add --edit` try `$VISUAL`, then `$EDITOR`, in place of
  a held editor (`mt go` fails with neither, `mt add` opens `vi`), and `mt`
  warns once listing the commands. A changed line asks again. An editor in your
  own `<config home>/mindtape/defaults.toml` needs no approval.
- **`mt views` lists and inspects views**, with `--json`.
- **`mt dicts` lists the dictionaries**, built-ins included, with each one's
  entry count and case, and `mt dicts <name>` prints its entries one per line,
  after `include`, `values` and `path` are merged. Both take `--json`.
- **`-w/--worktree <path>` and `$MINDTAPE_WORKTREE` point `mt` at another
  project.**
- **`mt @home` reads every project you track in one run.** A bare `mt @home`
  prints one board row per project, `mt @home ls ready` lists their tasks in
  one table grouped by project, and `mt @home check` checks them all. Each
  project loads in parallel under its own config, so 28 projects take about
  as long as the slowest one, and a project whose config won't load is a ⚠
  row instead of a dead run. Writes still go to one project at a time.
- **`~/.config/mindtape/at.toml` names projects and sets of projects.** An
  `[at.<name>]` entry holds `include` (literal paths, one-level `*` globs or
  other `@name`s), `exclude`, and `forks` (`false`, `true` or `"only"`, for
  linked git worktrees). Put `@name` right after `mt`. An entry with one
  literal path is a project, so `mt @sn ls` means `mt -w <path> ls`, and so is
  a directory an `include` matches by name. Two `blog` directories go by the
  shortest path suffix that tells them apart, as `mt @oss/blog ls`, and a bare
  `mt @blog` lists both with the suffix that picks each. Any other entry is a set. Every
  command but `ls`, `find`, `check` and `board` refuses a set before it runs,
  `mt @set at` and `mt @set config schema` included, naming a member to pick. `mt at`
  lists the entries, and `mt at <name>` lists a set's projects in aligned columns, a home path as `~/…`, marking
  forks. Both take `--json`. `mt --help` ends with a line on `@name`.
- **`mt @set check` checks every project of a set.** It prints each project's
  problems together in set order, each naming its project, and ends with
  `ok: 27 projects, 1904 tasks` or `3 of 30 projects failed`, which exits 1.
  A project whose config won't parse fails that way too. `--json` prints one
  object per project, the projects check in parallel, and `--commit-msg` and `--commits` refuse a set.
- **`mt board` shows one row per project**, and a bare `mt @home` runs
  `mt @home board`. Each row counts the project's open, ready and blocked
  tasks and names its next ready one, under that project's own config. The
  columns are `[[board.columns]]` in `at.toml`, each a `filter` count or a
  `top` task, with `sort` and `hide` beside them and `[at.<name>.board]` per
  set. A failed cell prints `?` with a note, a project whose config won't load
  is a `⚠` row and exits 1, `--all` shows the hidden rows and `--json` prints
  them all.
- **`mt _cli --json` describes the CLI**, its filter functions, the filter
  fields and which of them sort, the template slot kinds, the built-in link
  kinds with their rules, the `{date:FMT}` tokens and which commands run on a
  set, for tools and docs.
- **`--json` on every read command**, `mt graph` and `mt preset ls` included.
  `mt check --json` prints a `problems` array (`severity`, `file`, `line`,
  `place`, `rule`, `message`, `hints`) in the `schema_version` envelope.
- **Paths read the way your platform writes them.** On Windows, every path
  `mt` shows you uses `\`: the `file` column, `--format path`, an error's
  place such as `tasks\a.typ:3`, and the paths in a message, with no
  `.mindtape/templates\bug.typ` mix, and a command hint leaves a Windows path
  unquoted. What a program reads uses `/` on every platform: the `file` field
  of `--json` and `--format csv`, the `file` and `place` of `mt check --json`,
  and the paths of `mt at --json` and `mt board --json`. The global
  `--path-separator <SEP>` picks the separator of the paths shown to you, as
  in ripgrep and fd.

#### Filing tasks with `mt add`

- **`mt add <title…>` files a task from a template and checks it before writing.**
  It names the file from the title, writes it under the first root and prints
  its slug hash (`wrote tasks/x.typ (ksr)`, `slug` in `--format json`). A task
  the project would refuse is never written. `--print` shows the task after the
  same check, `--no-verify` skips the check for both, and a refused `--edit`
  buffer (opened with `[add] editor`, `$VISUAL` or `$EDITOR`) is parked in a
  temp file named on stderr. A refusal names the line that failed to load and
  hints only at templates that pin the field at fault. `mt add --list` lists
  the templates.
- **One token grammar carries every value.** `key=value` sets, `key+=value`
  appends to a list and `key@path` reads a file, after `--set` or bare after
  `--`, as in `mt add "Fix it" -- estimate.files=2 tags+=docs`. `+word` adds a
  tag. `-f` reads YAML or JSON values (`-f -` for stdin), and `MINDTAPE_ADD_*`
  env vars and the `--edit` buffer fill slots too.
- **Template slots.** `slot(..., example: ...)` shows a sample that
  `mt add --describe` prints, in text and `--describe=json`, and nothing files.
  A `text` or `raw` default or example can be a raw block, and a slot name may
  hold dots (`estimate.files`). A `text` slot escapes Typst markup, a `raw` slot
  splices verbatim, and an unknown `kind:` is an error. A slot that is a whole
  field with config `values` is a choice over them, `multichoice` for a
  `multiple` field. `--describe` refuses a title and suggests `-t`.
- **A code span in a `text` slot files escaped, with a warning** that names the
  slot and suggests `kind: "raw"`.
- **A YAML error in `mt add -f` carries a `hint:`.** A value that starts with a
  YAML indicator such as a backtick needs quotes, or a `|-` block.
- **A template's own `status` is the status `mt add` files it at**, dated today,
  and `--status` overrides it. The `tweak` template files done. Filed done, a
  task asks only for the fields a done task requires.
- **A strict framework priority gets one slot per input.** With
  `allow-manual = false`, where `ice(...)` is the only spelling, `mt add`
  splices `framework("ice", impact: ..., ...)` with a typed slot for each
  declared input, so a strict, required `[tasks.priority]` can still be filed.

#### Listing and filtering

- **`mt @set ls` and `mt @set find` list every project of a set in one
  table.** A `PROJECT` column comes first and rows group by project in set
  order. Each project applies its own default listing, `@view` and sort, and
  `-n` and `--skip` count per project. The footer reads `your filter · 9 of 61
  tasks in 27 projects`. `--json` prints one object per project with its
  `project` and `error`, and CSV gains a `project` column. A project that
  fails to list prints its error naming it after the rest, and `mt` exits 1.
- **`[views.<name>]` names a filter, sort and columns.** `mt ls @broken` applies
  a view whole, `@name` inside a filter (`'@summer && !@broken'`) or
  `in_view("name")` uses its filter, and `--sort @view` and `--columns @view`
  borrow its sort or columns. Views are checked at load, cycles included.
- **Bare `mt ls` picks its view from context.** The first `[[ls.rules]]` entry
  whose `condition` holds wins, using `on_branch(glob)`, `env(name)`,
  `weekday()` and `now()`, with `import-views` and its own overrides, else
  `[ls] default-view`, else the floor's `[views.default]`. `[ls] default-sort`
  sets the fallback sort. A filter argument replaces only the filter, so the
  rule's sort and columns stay, and the `applied:` footer names each facet's
  source, marking a rule that lost every facet as superseded. `mt ls ''` lists
  everything.
- **`-n`, `--skip` and a footer that says what was cut.** A cut table ends with
  `truncated: 20 of 143, next: mt ls -n 20 --skip 20`, and `--json` carries
  `truncated` (`shown`, `total`, `next_skip`, `null` when complete). CSV and the
  path formats stay clean.
  The `next page:` command keeps how you chose the project, so pasting it
  from any directory pages the same listing: `mt @sn ls -n 20 --skip 20`, or
  `mt -w ../x ls -n 20 --skip 20` with a quoted path when it needs one.
  `$MINDTAPE_WORKTREE` stays out, because the environment carries over.
- **The footer counts the task files that failed to load.** `mt ls`, `mt find`
  and their set forms end it with `· 1 broken`, as in `default view · 1 of 2
  tasks · 1 broken`. They still list the rest and exit 0, and `mt check` fails
  on the file.
- **Output formats.** `--format json` prints `{"tasks": [...], "applied": ...}`
  with a `retired` key when `touches()` ran, `--format csv` gives the
  root-relative `file` and stable `id`, and `--format path` or `path0` prints
  bare file paths for `xargs` and `fzf` (`contrib/fzf-mt-go.sh`).
- **Columns.** `slug#`, `assignee`, `why` (what a blocked task waits on, in
  `--json` too), `progress` and `children` join the set. Each
  `[ls.columns.<name>]` shows when its `when` expression holds, using
  `nonempty()`, `contested()`, `named()`, `blocked()`, `tty()` and `format()`,
  and the floor sets every default. `mt eval` and `[[on.flip]]`
  lists render columns the same way.
- **`mt ls -i` (`--interactive`) picks a task.** Type a hash to highlight it,
  `Enter` opens it in the editor, `Ctrl+Enter` opens every listed task, `Space`
  reloads, `Del` clears and `Esc` or `Ctrl+C` leaves. It needs a terminal.
- **`contains()` searches text.** `contains("bug")` sweeps `title`, `id` and
  `body`, `contains("bug", title, body)` names its fields, and
  `[ls] contains-fields` changes the default, with `note` (link notes) and
  `tags` on offer. `has_tag()` still tests a tag.
- **Filters read more of a task.** `status.name`, `status.date`, `status.note`
  and `status.index` filter and sort. `estimate.<unit>` reads one unit, names
  may be kebab-case (`has(x-goals)`), and an `x-<ns>` value compares like any
  field (a dict value takes only `has()` and `miss()`). `has(field, value)`
  tests a list, scalar or dict key, as in `has(tags, "frontend")`.
  `links("<kind>")` tests an edge kind, `ready` and `blocked` read the graph,
  and the root-relative path is `path`.
- **Functions compose.** `word(field, n)` takes the nth word, `matches(field,
  "regex")` tests a pattern, and `in_dict("name", <string>)` looks a word up, so
  `in_dict("verbs", word(title, 1))` checks a title's first word.
- **`count(<expr>)` counts matching tasks** across the loaded set, as in
  `count(status == "wip") <= 1`, evaluated once per command.
- **`changed("<states>", "<glob>"…)` counts changed files.** It reads `staged`,
  `worktree` or `staged+worktree` with include and `!` exclude globs, so
  `changed("staged+worktree", "crates/*/src/**") <= estimate.src-files` is one
  rule. A glob may be `@<dict>`, a path set. A comparison's right side may be a
  field or a count. Git runs read-only, once per command.
- **`touches("<path>")` finds the tasks that shaped a file**, through the `Refs:`
  trailers of the commits that changed it, following renames.
- **`topo` and `blocks` rank the dependency graph.** `topo` is a task's depth
  (0 when nothing blocks it), so ascending is a working order, and `blocks`
  counts the unfinished tasks waiting on it. Both read `depends-on` and any
  kind with `blocking = true`, and both filter and sort, as in
  `--sort topo --sort priority:desc`.
- **`[dicts.<name>]` names a set of strings once.** Sources are `values`, a
  `path` file (one entry per line) and `include` of other dicts, compared under
  `case = "fold"` (default) or `"exact"`. `mindtape-verbs` and
  `mindtape-dev-verbs` ship built in, and the `mindtape-` prefix is reserved.
  `[tasks.tags] allowed` and `[tasks.fields.<name>] values` take `@<dict>`
  entries, and an entry starting with `@` always names a dict.
- **Sorting is consistent.** Every field sorts a missing value last ascending
  and first descending. `--sort` takes every filter field plus the `ready`
  rank, `assignee` and `reviewed` included, and a direction other than `asc` or
  `desc` is an error.
- **`matches()` reads `body`, `note` and `tags`.** It reads the text-only
  fields `contains()` reads, so `matches(body, "(?m)^- TODO:")` finds a task
  that still holds a template's placeholder line. Before, it exited 2 with
  `unknown field: 'body'`.

#### Rules and checks

- **`[[tasks.rules]]` holds any convention as a filter expression.** An entry
  has `assert`, plus optional `name`, `when`, `message` and `severity` (`warn` by
  default, or `error`). `check = { typst = "<path>", function = "<name>",
  field = "<field>" }` replaces `assert` for a shape the filter language can't
  name, returning one string per breach. A breach reports as
  `rules.<name>`, or `rules[0]` unnamed, and every expression is dry-run at load.
  A work-in-progress cap is `assert = 'count(<when>) <= 2'`.
- **A rule refused by `in_dict()` says what missed.** Under the rule's own
  `message`, the breach names the word, the dictionary and up to three of its
  nearest entries, as in `hint: 'Login' is not in dict verbs; did you mean
  begin, join or log?`, then `hint: run mt dicts verbs to see its entries`.
  `mt check --json` carries both in `hints`. A call under `!` explains nothing.
- **Every write enforces the rules, not just `mt check`.** `mt add`, `set`,
  `flip`, `link`, `mv`, `import`, `recur` and `review` check the candidate, body
  rules included, and write nothing on an `error` breach. A warning prints and
  the write lands. A batch is checked as one set, a breach it opens on another
  task (a cap, a cycle) is one `note:` naming that task, and a refused rewrite
  leaves the file as it was.
- **Body rules.** `[[tasks.body.headers.rules]]` hold a task's heading tree to an
  `action` of `require`, `forbid`, `unique`, `order` or `allowlist`, and
  `[[tasks.body.content.rules]]` hold a section to `non-empty`, `min-words`,
  `max-words`, `must-match`, `must-not-match` or `density` (`pattern`, `max`,
  `per = "section" | "paragraph" | "sentence"`, code skipped whether fenced or
  inline). Both take a `name`, reported as `body.headers.rules.<name>`.
- **A content rule's `message` keeps the check's own words.** They print on a
  `note:` under the message, such as `section 'TO-BE' sentence 2 ("Should it
  also cover the board?") must carry at most 0 matches`, in `mt check`, in a
  refused write, and in a `notes` array that every `mt check --json` problem
  now carries.
- **Packs.** A config layer's `extends = [...]` pulls in a pack, named
  `<source>:<pack>` or given as a TOML file by path, and `disable = [...]`
  drops rules by name. `mindtape` is the one source known without a
  declaration, and `mindtape:tasks` is the pack built in. An old
  `mindtape-tasks` is refused as unknown, with `mindtape:tasks` as the
  suggestion. A later rule with the same `name` replaces an earlier one, and
  the rule arrays append across layers. `mt config show --origin` names each
  rule's pack or layer.
- **A pack carries any config key.** Its `[tasks.priority]`, views, statuses
  and the rest deep-merge just below the layer that extends it, so the layer's
  `[tasks.priority] allow-manual` keeps the pack's `framework` and the floor
  fills in the rest. Two packs in one `extends` that set one value differently
  fail, naming the dotted key and both packs, unless the extending layer sets
  that key itself. A pack may not declare `extends`, `disable`,
  `pack-sources`, `project.code`, `tasks.roots`, `templates.dirs` or
  `[typst]`. The library's `ConfigError::Invalid` carries a `hint`, which `mt`
  prints as `hint:`.
- **A project declares pack sources.** `[pack-sources.<name>]` names a git
  repository by `git` and `ref`, a tag, branch or commit, and
  `.mindtape/packs.lock` pins each one to a commit and a hash. Every config
  load refuses a source the lock lacks, or pins from another `git` or `ref`,
  as `pack source lock is stale: 'acme'`. Only the project's own
  `.mindtape/config.toml` may declare a source or extend a pack from one, and
  `mindtape` is taken. The library's `config::pack_sources::read_raw` reads
  the sources and the lock without loading the config.
- **A pack can be a directory.** An `extends` path naming a folder reads the
  `pack.toml` in it, and the folder's `templates/` joins `[templates] dirs`
  behind the project's own, so `mt add --list` lists both and a project
  template with the same name wins. The folder may sit outside the project. A
  `team.toml` beside a `team/` folder makes `extends = ["./team"]` ambiguous,
  and `mt` refuses it naming both.
- **A pack's check and dictionary files resolve from its directory.** A pack
  rule's `check` Typst module and a pack dictionary's `path` are read from
  the folder of a directory pack, or the one holding a pack file, not the
  project root. The check runs in a Typst world rooted there, so it imports
  the pack's own files and `@local` packages, never a file of the project. A
  rule or dictionary the project declares itself resolves from the project
  root as before.
- **`[[on.flip]]` hooks merge by name.** A hook takes an optional `name`. Hooks
  from every config layer and pack now add up instead of the nearest layer's
  replacing the rest, a later hook with the same `name` replaces the earlier
  one in place, and `disable = ["<name>"]` drops it. A hook with no `name`
  always appends. `mt config show --origin` labels a hook `on.flip.<name>` or
  `on.flip[<index>]`, and `mt rules` lists its actions under that label, such
  as `on.flip.stale-wip.actions[0]`.
- **A pack takes parameters.** It declares each with a default in `[params]`,
  and its expressions read it as `param("name")`. An `extends` entry
  `{ pack = "./team.toml", with = { max-files = 8 } }` sets the pack's own
  value, and `mt` writes it into every expression of the pack at load, skipping
  string literals and a rule's `message`. `mt` refuses a `with` key the pack
  doesn't declare, suggesting the nearest, a value of another type than the
  default, a `param()` naming no parameter, a `param()` in a layer's own
  expression, and one pack listed twice in one `extends`, even under two
  paths to the same file. A path pack's label is its canonical path. The
  config schema tags each expression key with `x-expression` and its
  language.
- **`mt config show --origin` names the pack behind each key and parameter.**
  After the rule lines it prints `key <path>: <origin>` for each value a pack
  set, naming the layer instead when the layer replaced it, and `param <name> =
  <value>: <set by>, for pack <pack>` for each parameter, where `<set by>` is
  the layer whose `with` set it or `default`. The library's `Config` keeps the
  record: `key_origins()` and `param_origins()`.
- **A config warning points into the pack that holds its key.** A filter in a
  pack's rule that names an undeclared `x-` field now warns at that pack's
  file and line, as `team.toml:6: tasks.rules[0].assert: ...`, not at the
  project config. `Config::warning_place` gives the place.
- **The library fetches a locked pack source into a cache.**
  `config::pack_sources::fetch` runs `git fetch` for the source's `ref`, with
  the caller's `GIT_*` repository variables dropped, fetched objects checked
  and only https, ssh, git and local paths allowed. It writes the locked
  commit's files from git's own objects, so no `core.autocrlf`,
  `.gitattributes` or filter changes a byte, and renames the tree to
  `<cache root>/<sha256>/`. `config::pack_sources::hash` is that sha256, over
  every file framed by its path and length. A symlink, a submodule, a path
  that is not ASCII, has an empty, `.` or `..` part, or names something
  Windows can't hold (`C:x`, `a\b`, `CON`, a trailing dot), two spellings of
  one path in different case, or a hash other than the lock's fails, on every
  platform. A SHA-256 repository fetches by its 64-digit commit, two fetches
  of one tree at once both pass, and a fetch sweeps scratch directories over
  an hour old.
- **A config error names the layer or pack that holds its key.** An unknown
  or wrong-typed key in a pack or an ancestor `defaults.toml` fails as
  `team.toml:3:2: can't parse config: unknown field 'projet'`, and a pack from
  the binary reads `pack mindtape:tasks`. A bad value a pack sets, such as a
  view's filter, is placed at the pack's line, and a pack rule's bad expression
  at its own `[[tasks.rules]]` table, where `mt` used to point at a line of
  `.mindtape/config.toml` that held neither. A key no file declares in full has
  no place, and the error leads with the key alone.
- **A pack from a declared source resolves from the cache.** `acme:commits`
  reads `commits.toml`, or `commits/pack.toml` for a folder pack, in
  `<cache>/mindtape/packs/<sha256>/`, the tree the lock's hash names, and
  `mt config show --origin` labels its rules `pack acme:commits`. Every load
  hashes each source's tree once, before reading it, and refuses one that
  doesn't match the lock, naming its directory. A source the cache lacks fails as
  `pack source not installed: 'acme'`, with a hint to run `mt packs install`,
  and an unknown pack lists the ones the tree holds. A pack name takes letters,
  digits, `-` and `_`, a cached pack's dictionary `path` must stay inside its
  tree, and any pack's `check` module must stay inside the pack's directory.
  The cache is `$MINDTAPE_CACHE_HOME`, else the platform cache directory, such
  as `~/.cache` on Linux. The library adds `config::pack_sources::cache_root`
  and `load_config_layered_in`, which takes the cache, while
  `load_config_layered_from` reads none.
- **`mt packs install` fetches the pack sources the lock pins.** For each
  declared source whose tree the cache lacks it fetches the locked commit,
  checks its hash against the lock and prints `fetched acme 3f2c1a9 into
  <dir>`, then counts the rest as `1 source up to date`. Like `npm ci`, it
  refuses a lock that disagrees with `[pack-sources]`, with a hint to run
  `mt packs update`. It reads the sources without loading the config, writes
  only the cache, and takes `--json`. A relative `git` path is read from the
  project root, which the library's `config::pack_sources::locate` resolves,
  and a drive-relative one such as `C:packs` is refused on every platform.
  Every git command runs in the cache root and searches no further, so no
  repository around the project, nor its config, takes part.
- **`mt packs update` moves pack sources along their `ref`.** It resolves
  each source's `ref` with `git ls-remote`, the peeled commit of an annotated
  tag and a tag before a branch of the same name, or takes a 40- or 64-digit
  `ref` as the commit. It fetches each moved source, rewrites its lock entry,
  and prints `acme v1: 3f2c1a9 → 8d01e44`, `acme v1: locked 3f2c1a9` for a
  new one, or `acme v1: up to date`. It drops the entries no source declares,
  takes source names to update only those, and writes `.mindtape/packs.lock`
  once, atomically, after every fetch passed. It prints its report only after
  that write, so a failed update prints its error alone. The library adds
  `config::pack_sources::resolve` and `write_lock`.
- **`mt packs update` prints what a moved source changes.** Under each moved
  source it lists the packs added (`+`), changed (`~`) or removed (`-`), and
  in a changed pack each key, rule and array entry, such as
  `~ rule tasks.rules.changelog` or `+ on.flip.gate`, compared as parsed TOML
  so a reformatted pack shows nothing. Every new `run` or `editor` line
  prints in full under its entry, and every other file of the source as
  `~ file team/check.typ`. When the old tree isn't cached it fetches it by
  its commit from the old `git`, then from the source's `git`, since a
  source may move hosts. When both fail it warns and lists the new tree as
  all added, so no new command goes unlisted. The library adds
  `config::pack_sources::diff_trees`.
- **`mt rules` lists the rules that apply, one line each.** A line is the
  rule's severity, its name as `mt config show --origin` prints it, and the
  message a breach prints, after packs, overrides and `disable`. A rule with no
  `severity` shows the level `mt` applies, and an `[[on.flip]]` action with a
  `message` is listed too. `--for add|commit|flip` keeps what that step checks,
  and `--json` adds the section, `when`, `assert` and a `check` rule's
  function. The library's `active_rules` returns the same list as
  `ActiveRule` records, and the config schema gives `warn` as the default
  `severity` of `[[tasks.rules]]` and `[[commits.rules]]`.
- **The `mindtape:tasks` pack ships the flagship practice.** It holds the
  section shape (Problem, TO-BE, Changes, Out of scope, plus Environment,
  Alternatives, Source of truth or Rollback by kind), heading order, 🔴/🟢
  markers, word caps, an em-dash density cap, `no-open-questions` (a `?` that
  ends a sentence of an open task's TO-BE, Changes, Out of scope or Dogfood,
  outside code) and `imperative-title`, and each message says the next step.
  Its commit rules are `work-names-a-task`,
  `flip-with-work` (a `wip` or `done` flip rides with its work; a `decision`
  task, a `milestone` or an `mt rm` of other tasks counts) and `named-tasks-finish-at-the-tip`.
- **The `mindtape:wip-caps` and `mindtape:budget` packs ship the WIP caps and
  the size budget.** `wip-caps` holds `milestone-wip-cap` and `leaf-wip-cap`,
  with `milestones = 1` and `leaves = 1` as parameters. `budget` holds
  `judgment-stays-small`, which skips a milestone, and `src-budget`, with
  `min-difficulty = 3` and `max-files = 5` as parameters. It also sets the
  `src-files` estimate unit, its `@source` query and a `source` path set of
  `**`, which a project's own `[dicts.source]` replaces.
- **The `mindtape:tweaks` and `mindtape:commits` packs ship the tweak and commit
  rules.** `tweaks` holds `tweak-lands-done` and `tweak-stays-one-file`, with a
  `source` path set of `**` that equals `mindtape:budget`'s, so a project
  adopts both. `commits` holds `refs-task-is-started` and
  `changelog-with-product-change`, which skips a `fixup!`, `squash!` or `amend!`
  subject and a `Changelog: none` trailer, with a `product` path set of `**`
  that a project replaces.
- **The `mindtape:dogfood` pack ships the Dogfood section, and `mindtape:tasks`
  declares `kind`.** `dogfood` holds `one-dogfood-section`,
  `dogfood-after-out-of-scope`, `dogfood-non-empty`, `dogfood-word-cap` and a
  `section-allowlist` that admits Dogfood, which replaces the tasks pack's
  allowlist when listed after it. `mindtape:tasks` now declares
  `[tasks.fields.kind]` (`feat`, `fix`, `refactor`, `docs`, `test`, `dev`,
  `milestone`, required of an open task) and `[tasks.comments]` with
  `policy = "forbid"`, so a project that extends it alone needs neither.
- **The `mindtape:flow` and `mindtape:ice` packs ship the status legend and
  the ICE priority.** `flow` restates the floor's six statuses with their `to`
  edges and `unblocked` flags, and holds the `stale-wip` hook, with `days = 30`
  as a parameter. A project's own `[[tasks.status]]` replaces the legend whole.
  `ice` sets `framework = "ice"`, `allow-manual = false`, `required` and
  `example` under `[tasks.priority]`, so the floor's scale and bands show
  through.
- **Field rules live in one descriptor.** `[tasks.fields.<name>]` (a project
  field such as `[tasks.fields.x-<ns>]` included), `[tasks.assignee]`,
  `[tasks.tags]`, `[tasks.estimate]` and the numeric scales take `values`,
  `default`, `required`, `example` and `values-when`. `required` is `true`,
  `false` or a filter such as `"!terminal"`. `multiple = true` makes an
  `x-<ns>` field a list, with `values` checked per element. Any other key in
  `[tasks.fields]` fails the load. Tags and estimate units are checked on open
  tasks only, and a filter naming an undeclared `x-` field warns with the
  nearest one.
- **`mt check` checks templates too.** It fills every template with each slot's
  `example`, else its `default`, and reports breaches at the template's file
  and line, the built-in one at `[templates] fallback-severity`. A template
  that fails to load reports like a task file, and a `text` slot whose example
  shows a code span is refused.
- **`mt check` reports on stderr and ends with a count**, such as
  `error: 3 problems in 2 tasks`, so `mt check 2>/dev/null` prints only `ok:`.
  A rule skipped for lack of git points at its own config entry.

#### Commits

- **`mt check --commit-msg <file>` checks a commit from a hook.** The
  `[commits] trailer` (default `Refs`) names tasks by stem, and a path or a
  stem naming no task is refused with the stem to write. `git commit --amend`
  is judged against the replaced commit's parent.
- **`[[commits.rules]]` write commit policy in the filter language.** A rule
  reads `subject`, `refs`, `trailers`, the staged `files` and `tasks_only`, and
  `count(files, "glob"…)` counts files. `scope = "task"` runs per task the
  commit changes or names, through `head(...)`, `staged(...)`, `worktree(...)`,
  `exists`, `named`, `into("s")` and `retires_other`. `scope = "tip"` runs once
  per named task, over the range's newest commit.
- **`mt check --commits <range>` holds past commits to the rules**, each against
  its first parent. A rule reading `worktree(...)` or `changed(...)` is skipped
  and reported, and each problem names its commit.
- **The `mindtape:tasks` pack's `work-names-a-task` skips a `fixup!`, `squash!`
  or `amend!` commit**, since autosquash drops its message.
- **A commit rule reads `in_range`**, true under `mt check --commits` and false
  under `mt check --commit-msg`. The pack's `no-unsquashed-fixup` uses it to
  refuse a range that still holds a `fixup!`, `squash!` or `amend!` commit.

#### Flip hooks

- **`[[on.flip]]` runs actions when a task changes status.** `when` is a filter
  over the task before the write plus `into("status")`. `{ show = "text" }`
  prints, `{ list = "filter or @view", title = "..." }` lists tasks, and
  `{ run = "cmd", gate = true, message = "..." }` refuses the flip when the
  command fails. A gate without `run` refuses outright. `--force` waives a gate
  and records it in the note. Commands run through `sh -c` (`cmd /C` on
  Windows) from the project root with `MINDTAPE_TASK_FILE`, `MINDTAPE_TASK_STEM`
  and `MINDTAPE_TASK_STATUS` set, and `show` and `list` go quiet under
  `--quiet` or a pipe. Read commands run nothing. The `gated` preset lists the
  open work on the way into `wip` and gates the way into `done`.
- **A `run` takes an array, run with no shell.** An `[[on.flip]]` `run` or a
  `[[tasks.waits]]` checker's `run` is a string for `sh -c` (`cmd /C` on
  Windows), as before, or an array such as `["cargo", "test"]`, whose program
  `mt` starts directly, the same on every OS. A checker's `{id}` fills each item
  on its own, so no shell reads it. `mt allow` lists an array as written, and
  turning a string into an array, or back, asks again.

#### Config and environment

- **A JSON Schema for `.mindtape/config.toml`.** `mt install` writes it,
  `mt config schema` prints it, and a schema-aware editor reads the `#:schema`
  line `mt init` writes. Its descriptions read as user docs.
- **A JSON Schema for `at.toml`.** `mt install` writes `at.schema.json` beside
  `config.schema.json`, so a `#:schema ./at.schema.json` line gets your editor
  completing `include`, `exclude`, `forks` and the `[board]` keys.
- **Config layers.** `~/.config/mindtape/defaults.toml`, ancestor
  `.mindtape/defaults.toml` files and the project config merge in order.
- **`$MINDTAPE_CONFIG_HOME`, `$MINDTAPE_DATA_HOME` and `$MINDTAPE_CACHE_HOME`
  move the per-user directories** on every platform, for reading, `mt install` and package
  loading alike. Set but empty means none.
- **`$MINDTAPE_NOW` pins today**, as a `YYYY-MM-DD` date or an RFC 3339
  timestamp, for every stamp, `now()`, `stale(N)` and `mt recur`. A malformed
  value is an error, and `$SOURCE_DATE_EPOCH` is ignored.
- **A content-hash cache under `.mindtape/cache/`** skips evaluating unchanged
  task files. A change to the file, a module it imports, the config, the prelude
  or `mt` re-reads it, and `MINDTAPE_NO_CACHE=1` bypasses it. Read commands
  fill the cache but never change the authored tree.
- **Writes come out typstyle-formatted.** `[format] enabled = false` keeps raw
  splices.
- **Windows binaries.** Releases attach `mindtape-x86_64-pc-windows-msvc.exe`
  beside the Linux and macOS builds, and CI tests on Windows. `mt add --edit`
  falls back to `notepad` there.

#### Docs and skill

- **Every docs page has a Markdown copy**, and `/llms.txt` lists them all. The
  skill points agents at it.
- **The docs open on the problems Mindtape solves**, using the
  `examples/api-service` backlog, with a page per problem. The sidebar groups
  pages by job, and terms are defined at first use.
- **New pages.** One per `mt` command under `/cli/`, `/task-files/` for the
  Typst in a task file and its common mistakes, `/packs/`, rendered
  graphs of the links and the legend, and the language server's completions and
  diagnostics on a task file.
- **The docs build their lists from the code.** The filter fields, link kinds,
  slot kinds, `at.toml` keys, the shipped board and the commands that run on a
  set all render from what `mt` itself knows, and the docs build fails when a
  page names a key or value `mt` doesn't. The schema page shows the real JSON
  of a set and of the board, and `mt --help`, the quickstart and the sidebar
  lead to reading many projects with `mt @name`.
- **The agents page names the skill installers**, `gh skill install` and
  `npx skills add`.
- **The skill files verb-first titles** and leads `-f` with YAML.

#### Library

- **The `mindtape` crate is the domain library behind `mt`**, over seven
  crates.io crates (`typst-world`, `typst-harvest`, `typst-cst`, `typst-edit`,
  `typst-cleanup`, `swhid-mint`, `artifact-gate`). Areas live in folders
  (`mindtape::filter`, `config`, `commit`, `graph`, `model`, `loader`, `body`,
  `validate`, `template`, `recur`, `emit`, `link`, `git`), with root re-exports.
  Public entry points include `check_candidate`, `check_candidates`,
  `check_body_rules`, `BodyRules`, `Checked::elsewhere`, `resolve_ref`
  (`Base::Cwd` or `Base::Linker`, `Resolved`, `RefError::Ambiguous`,
  `RefError::NoMatch`), `relative_target`, `Severity`, `Violation` with its
  optional severity and `ViolationKind`, `write_atomic`, `shell`,
  `config_schema_json`, `map_canonical`, `stem_for_title`, `emit_task`,
  `package_overrides`, `package_root` and `sort::sort_fields`. `LoadError`
  carries `line`, `column`, `hints`, `place()` and `region`, the `CallRegion`
  that `TaskCallSpans::region_at` gives its point. `LoadOutcome` carries
  `warnings`, `ConfigError::Invalid` carries a `ConfigPlace`,
  `naming::disambiguate` returns `NamingError::Exhausted` past 10,000 tries, and
  recurrence catch-up returns `RecurError::CatchUpExhausted`.
- **`mindtape::load_one(root, config, path)` loads one task file.** It reads
  through the same content-hash cache as `load_project`, annotates waits the same
  way, and returns `Ok(Some(task))`, `Ok(None)` for a file with no `task.with`,
  or the file's `LoadError`. A path outside every task root, or not a `.typ`
  file, is an error. `topo`, `blocks`, `children` and `progress` stay empty,
  since they need the whole set.

### Changed

- **One error format.** Every stderr line starts with `error:`, `hint:`, `note:`
  or `warning:`, coloured on the prefix in a terminal, with typed values in
  single quotes and near misses as `hint: did you mean x?`. A wrong command
  line, an unknown field or a filter that doesn't parse exits 2. Rust's `Error:`
  and `Caused by:` lines are gone, and each failure is reported once, with no
  summary of its own. Outside a project, `mt` names `mt init` and `-w <path>`.
- **Config errors name their file and line**, as in
  `error: .mindtape/config.toml:5: views.broken.sort: unknown sort field: 'nofield'`,
  for every layer and pack. An unknown status in a filter or view fails and
  suggests the nearest one.
- **Filter errors say what to do**, as in `a '(' is never closed` or
  `'~' isn't an operator` with a `matches()` hint, and show no Rust type.
- **Today is the local calendar date** (`$TZ` on Unix), not UTC, unless
  `$MINDTAPE_NOW` pins it.
- **`--help` explains each flag in a sentence or two**, and the name is spelled
  Mindtape throughout.
- **`cargo install mindtape-cli` builds faster**, with thin LTO.
- **`--hyperlinks` belongs to `ls`, `find` and `flip`**, the commands that
  print a task table, so write it after the command, as in
  `mt ls --hyperlinks always`. `mt board` and `mt at` no longer list it, and its
  help and the `[ls] hyperlinks` schema text name the `slug#` and `file` columns.
- **The config schema descriptions read as plain sentences**, with no em dashes
  and no `[section]` lead-in. `mt config schema`, the hover text in an editor
  and the Configuration page of the docs site now share one voice.

### Removed

- **`search()`**, replaced by `contains()`.
- **The implicit `lib/` package.** A project whose `lib/typst.toml` named the
  package `mindtape` resolved `@local/mindtape` from there with no entry. Pin
  it with `[[typst.local-packages]]` instead, as this repository does.
- **Spellings from 0.3's development.** They never shipped and have no alias.
  The gone ones are `[handle] check-len` (handles are stem hashes now),
  `[[tasks.limits]]` (use `count()` in a rule), `[tasks.estimate.drift]` and
  `[[tasks.estimate.max]]` or `min` (use a rule with `estimate.<unit>` or
  `changed()`), `[ls] default-filter` (use `default-view`), `mt ls --all` (use
  `mt ls ''`), `mt install-lib`, `key[]=value`, `required = "non-terminal"`,
  the `file` filter field (use `path`), `has(depends_on)`, the `typst` slot
  kind (use `raw`), `[ls.columns.<name>] visibility` and `rules` (use `when`),
  the `rrule` cargo feature, `mindtape::sort::SORT_FIELDS` and
  `LimitSeverity`.

### Fixed

- **The `file` column stays short under a short or symlinked directory.** On
  Windows, from a directory spelled with a short name such as `RUNNER~1`, the
  column climbed to the drive, as in `..\..\..\..\..\runneradmin\...\a.typ`,
  because the working directory and the project root were spelled two ways.
  Both resolve to their canonical form now.
- **A flip hook can't flip its own task in a loop.** An `[[on.flip]]` command
  that ran `mt flip done` on the task it ran for started the same hook again,
  without end. Every command gets the flips in progress in
  `MINDTAPE_FLIP_CHAIN` now, and a nested flip that repeats one is refused
  with the chain named. A hook that flips another task still runs that
  task's hooks, up to 16 flips deep.
- **A checker that runs `mt` answers once.** A `[[tasks.waits]]` checker such
  as `mt ls ready` loaded its own project, ran itself again and never came
  back. Every checker runs with `MINDTAPE_WAITS_CHECKER=1` now, and an `mt`
  that sees it runs no checker, so its waits read `unknown: asked inside a
  checker`.
- **A fresh `gated` project closes a task on any OS.** Its `done` gate was a
  `grep` shell line, so `mt done` refused until `mt allow`, and `cmd /C` on
  Windows couldn't run it at all. It's a filter condition now,
  `matches(body, "(?m)^\s*- TODO:")`, which runs no command. No shipped
  preset, `mt init` answer set or `mindtape:` pack declares a `run`.
- **A hyperlink on Windows opens its task.** The `slug#` and `file` links
  read `file://C:\proj\tasks\a.typ`, which names a host `C:`, or mixed both
  separators, as in `file:///home/user/proj\truth/...`. They're RFC 8089 URIs
  now: `file:///C:/proj/tasks/a.typ`, with `/`, a percent-encoded space, no
  `\\?\` prefix, and `file://server/share/...` for a UNC path. The
  `#:schema` line `mt init --schema local` writes is one too.
- **A `check` rule gets an infinite or NaN float from an `x-` field.** `mt`
  wrote it into the call as Rust's `inf` or `NaN`, so the rule broke with
  `unknown variable: inf`. It's Typst's `float.inf` and `float.nan` now.
- **Task files in a folder load on Windows.** Each one failed with `bad
  virtual path "tasks\\alpha.typ": path contains backslash`, so a project
  with a `tasks/` root loaded nothing there. `mt` now names every file to
  Typst with `/`, as on Linux and macOS.
- **No `\\?\` paths on Windows, and pack errors stay relative.** `mt -w`
  printed task files as `\\?\C:\...`, and an error in a pack named its
  absolute path whenever the project root was spelled another way than the
  resolved pack, as through a symlink or a short `RUNNER~1` name. Paths now
  resolve through one helper that drops the prefix, and a pack under the
  project is named relative to it.
- **A tombstone written on Windows resolves everywhere.** `mt rm` wrote its
  `path=` with `\`, as in `swh:1:rev:…;path=tasks\gone.typ`, and git paths
  use `/`. It writes `/` now.
- **`mt add --to` refuses `\etc` and `C:etc` on Windows.** Neither is absolute
  there, so both got past the check, and joining either left the destination
  root.
- **A failed read ends without a stray period on Windows.** Windows ends its
  reasons with one, so `can't read: 'a.json': the system cannot find the file
  specified.` had it mid-sentence.
- **`mt rm --dry-run` refuses an uncommitted task the way `mt rm` does.** It
  named only the first file git couldn't pin, as `task file has uncommitted
  changes`, while the real run listed every one under `cannot remove`. Both
  list them all now.
- **A bare `Refs:` value is the stem as written.** `Refs: foo.task-261023`
  read as `foo`, so `mt check --commits` said it named no task and
  `touches()` matched nothing. Only a value holding `/` or `\`, or ending in
  `.typ`, reads as a path and loses its extension.

- **`mt install` puts the prelude where Typst and tinymist look, on Windows
  too.** It wrote under `%LOCALAPPDATA%\typst\packages` while both read
  `%APPDATA%\typst\packages`, so tinymist never found it. `mt install` and task
  files now share the directory typst-world resolves for Typst, and a set
  `$TYPST_PACKAGE_PATH` moves it on every platform, as it does for `typst`. On
  Windows, run `mt install` once more and delete the old copy.
- **`mt find` names a task file that fails to load.** It used to skip the file
  without a word, while `mt ls` warned. Both print the same warning now, and
  `mt find` still lists the rest and exits 0.
- **A misspelled status helper points at the statuses, not at `#`.**
  `status: finished(…)` used to get the advice about a literal `#` in a task
  body. Now an unknown name in `status:` hints `run mt flip --list to see the
  statuses`, any other unknown name in the `task.with(...)` header gets no
  hint, and only one outside the header keeps the `#` advice.
- **A hint inside a set runs in the project it came from.** Under blog's
  error, `mt @work check` used to hint `run mt flip --list to see the
  statuses`, which ran in whatever project you stood in. Now every problem a
  member prints names its `mt` commands with the member's `@name`, as in
  `run mt @blog flip --list to see the statuses`. In `mt @work ls @nope`, a
  project that lacks the view hints `run mt @blog views to see the views`, and
  a member's warning about commands you haven't allowed ends in `mt @blog
  allow` and `note: project: blog`. A command that reads no project, such as
  `mt install`, stays bare.
- **A hint under `mt @blog` or `-w` runs on that same project.** `mt @blog
  check` used to hint `run mt flip --list to see the statuses`, which fails
  typed where you stand. Now a hint's `mt` command carries the `@blog` or
  `-w <dir>` you gave, as in `run mt @blog flip --list to see the statuses`. A
  run inside the project, or one `$MINDTAPE_WORKTREE` points at, keeps its
  hints bare, and so does a command that reads no project, such as `mt preset
  ls`.
- **A second `mt init` fails.** Over an existing config it used to print a note
  and exit 0, so a script never knew nothing was written. Now it exits 1 with
  `error: config already exists` and the hint to pass `--force`.
- **A mistyped slot kind lists every kind `mt add` accepts.** The error left
  out `multichoice`, so a template author who wrote `multi-choice` was told
  to pick from ten kinds when there are eleven.
- **`mt ls --format csv` ends with one newline.** It used to print a blank
  line after the last record, so a script that read the listing saw an empty
  last row. An empty listing is now `id,title` and one newline.
- **`mt ls --format path` prints nothing when no task matches.** It used to
  print a lone newline, so `mt ls blocked --format path | wc -l` said 1.
- **A reader that stops reading no longer panics `mt`.** `mt ls | head -3`
  ends cleanly, and a real write error such as a full disk still fails.
- **A killed write can't leave a task file empty or torn.** Writes go through
  a temp file and a rename, and `mt add` never overwrites a file that appeared
  meanwhile.
- **`mt rm` writes retargeted links with `/` on Windows**, and stops suggesting
  a commit outside a git repository.
- **`mindtape-cli` builds from its published tarball**, carrying its own copy
  of the prelude.
- **An injected `status:` brings its own comma**, so a one-line template files
  a task that parses.

### The rewrite (2026-06-14)

#### Added

- **Per-file task model** — one task per file via `#show: task.with(...)`, with
  a `(name, date, note)` status, configurable enum/number core fields, task
  links, tags, and an `x-<ns>` extension seam for downstream tools
- **`typst-harvest` crate** — a package-agnostic, eval-only Typst World plus
  labelled-metadata-marker harvesting; a reusable substrate for file-based tools
- **`.mindtape/config.toml`** — per-project status lifecycle, enum/number field
  constraints (required-unless-terminal, bounds), tag allow-list, default filter
- **`mt check`** — config-driven validation incl. link resolution
- **`mt install`** — installs the Typst library (once per machine)
- **`mt init`** — scaffolds project config (once per project)
- Dev tooling: parallel `just check`, sccache, cargo-machete, linecop, outdatty

#### Changed

- Split into a three-crate workspace: `typst-harvest`, `mindtape` (library),
  `mindtape-cli` (binary). The filter language now runs over live-evaluated
  tasks instead of SQL
- Typst library bumped to 0.2.0 (new task DSL; breaking)

#### Removed

- The `watch` daemon, the SQLite index, the `mindtape-store` crate,
  eval-hash skipping, the global cross-project agenda, inline checkbox markers
  and `#id()` identity, and the NixOS service module

### The agenda era (2026-03-23)

#### Added

- **Global agenda filter** — `[agenda]` now supports a top-level `filter` field
  that is AND-ed into every task section, e.g. hide tasks with a future
  `#start()` date across all sections
- **Default `#start()` filter** in the built-in agenda: tasks whose start date
  hasn't arrived are automatically hidden

#### Changed

- **Agenda config restructured** — `[[agenda]]` sections are now nested under
  `[agenda]` as `[[agenda.sections]]`, enabling agenda-level settings alongside
  per-section configuration (breaking change to config format)

#### Fixed

- Resolve workspace version for naersk Nix build

## [0.2.0] - 2026-03-16

### Added

- **`mindtape agenda`** subcommand — configurable Typst-rendered agenda with
  pluggable sections (task list, file index)
- **File index section** for the agenda, showing indexed files and their status
- **`mindtape inspect`** improvements — comfy-table rendering, `--format typst`
  output, `~`-shortened paths, and file indexing error tracking

### Fixed

- Exclude imported duplicate tasks from query results
- Exclude nested sub-items from parent task title during evaluation
- Clear stale file errors on unchanged content hash and prune deleted files on scan
- Remove incorrect header from `mindtape list` output, adjust header levels

### Changed

- CI: use stable Rust toolchain, guard unnecessary workflow runs, allow manual
  workflow dispatch

## [0.1.0] - 2026-03-07

Initial release.

### Added

- **Typst-based task format** with `#due()`, `#start()`, `#id()`, `#tag()`,
  `#rank()` metadata functions and `#high`, `#medium`, `#low` aliases
- **Typst evaluation engine** (`mindtape-eval`) — extracts structured task data
  from `.typ` files using `typst-eval`, with AST-based write-back support
- **SQLite store** (`mindtape-store`) — indexes tasks into a queryable database
  with FTS5 full-text search, schema migrations, and a `Store` trait abstraction
- **File watcher** with `.gitignore`-aware filtering, hot-reload config, and
  cross-file dependency tracking
- **CLI commands**:
  - `mindtape <file>` — evaluate a single Typst file
  - `mindtape watch` — watch folders and build the index
  - `mindtape list` — query tasks with `--filter` expressions, `--sort`, and
    `--format` (table/json/csv/typst) output
  - `mindtape check <id>` — toggle task checkboxes (writes back to `.typ` files)
  - `mindtape set <id>` — update task properties (due, start, rank, tags)
  - `mindtape inspect` — show index stats, files, and dependency graphs
  - `mindtape id` — generate and convert base62-encoded UUIDv7 task IDs
  - `mindtape init` — install the Typst prelude library
  - `mindtape eval` — evaluate filter expressions
  - `mindtape deps` — show file dependencies
- **Filter expressions**: `has(due)`, `miss(tag)`, `has_tag("backend")`,
  `search("auth")`, comparisons on `due`, `start`, `rank`, and boolean combinators
- **NixOS module** for declarative service configuration
- **Cross-platform release binaries** (Linux x86_64/aarch64, macOS x86_64/aarch64)

[0.6.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.6.0
[0.5.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.5.0
[0.4.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.4.0
[0.3.1]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.3.1
[0.3.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.3.0
[0.2.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.2.0
[0.1.0]: https://github.com/mlavrinenko/mindtape/releases/tag/v0.1.0
