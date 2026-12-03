# Editing a task file by hand

Reference for the mindtape skill. Read this only when a task needs what no
command writes: the body, a framework priority, the `estimate` dict, or a list
inside an `x-<ns>` record. Change everything else with `mt` commands. A hand
edit bypasses the work `mt` commands perform: status stamping, slug and hash
assignment, link injection and resolution, and field validation.

## Naming a task

Every command takes a task by stem, by path from the working directory, or by
the `slug#` hash `mt ls` prints. A stem or a hash finds the task in any folder.
The hash changes when `mt mv` renames the stem, and it grows when a new task
shares its prefix, so `mt` refuses a hash several tasks share rather than pick
one. Link a task's file path when you name it to a person.

| To change | Run |
|-----------|-----|
| `links:` | `mt link`, one typed edge at a time or from an adjacency map. It checks the kind, the target and the note rule before it writes. |
| `title`, `priority` (the raw number), `difficulty`, `assignee`, `waits-on`, `tags`, `due`, `start`, and each `x-<ns>` field the config declares | `mt set <task> <field>=<value>`. It validates before it writes. |
| One leaf of an `x-<ns>` record | `mt set <task> <path>=<value>`, as in `mt set 7tw x-goals.product.effect=helps`. It rewrites that value and leaves the rest of the literal as written. |
| Status | `mt <status> <task>` |

A task file is Typst. Edit the fields inside `task.with(...)`:

```typ
#import "@local/mindtape:0.4.0": *
#show: task.with(
  title: "Fix login bug",
  status: wip(2026, 6, 28)[started investigation],  // (name, y, m, d)[note]
  priority: 6,                          // raw int, or a call like ice(...)
  difficulty: 3,
  x-kind: "bug",                        // declared enum from config
  assignee: "ada",                      // actor working it, config-bounded
  estimate: (hours: 4),                 // optional unit dict
  links: depends-on("other-task.typ"),  // path from this file to the target
  tags: ("backend",),
  due: on(2026, 7, 1),                  // ISO date, or omit
)
```

Rules:

- Keep one task per file. The stem is the identity, so a rename breaks inbound
  links. To retire a task, run `mt rm`, which rewrites them to tombstones.
  Without git, `[rm] strategy` decides: `reject` (the default, lists the
  referrers), `unlink`, or `retire` (keeps the file, flips the status).
- Take statuses, kinds, the priority scale and tags from
  `.mindtape/config.toml`.
- Name a custom field `x-<ns>`, such as `x-speconaut: ...`, and declare that
  name in `[tasks.fields]` or retire it in `[tasks.retired]`. An undeclared
  name fails with `undeclared x-field: x-speconaut; declare it in
  [tasks.fields.x-speconaut]`. Every other field name is a declared parameter
  of `task`, so a typo fails instead of becoming an extension: a field written
  `titel:` fails with `unexpected argument: titel`. A project whose rules rate goals writes a
  `== Goals` section after `Dogfood`, one marker per goal:
  `#Helps(adopter, to: <goal>)[why]`,
  `#Hinders(maintainer, from: <goal>)[why]` and `#Neutral(<goal>, ...)`. The
  core provides `task` and the reserved `markers` check input, not the goal
  DSL. The project owns the DSL: this repo's `truth/goal-dsl.typ` declares the
  helpers and the check, `truth/goals.typ` and `truth/process-goals.typ` hold
  the registries, and `truth/lib.typ` wires the check with both. A template
  carries the whole section in one `goals` raw slot, whose value starts with
  the `== Goals` heading, and the body adds no second one. The slot's example
  is the whole section:

  ```typ
  == Goals

  + #Helps(adopter, to: guide-the-implementer)[why].
  + #Neutral(read-tasks-at-a-glance, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
  ```
- Pass an edge helper plain path strings, never `link("a.typ")`. A `link(...)`
  is content, so the helper treats it as the trailing note. A `link(...)`, a
  second note, a named argument or a non-string is an eval error naming the
  helper, and the edge is never silently dropped.
- Write the body as Typst. A bare `//` starts a line comment and swallows the
  rest of the line, and under `[tasks.comments] policy = "forbid"` `mt check`
  rejects the file. `https://…` is safe, because Typst links it. Put
  `file://`, other URL schemes and any literal `//` in backticks.
- Open `AS-IS` with one plain line that carries the essence, then the numbered
  steps. The line is not a bullet, not a marker and not a fragment, and it ends
  with a period or a colon. The `mindtape:tasks` pack refuses an `AS-IS` that
  opens on a step.
- After any hand edit, run `mt check`. It reports a wrong-typed value as a
  violation naming its position (`tags[1]`, `estimate.days`, `recur.on[1]`),
  never as an unset field. It names a file that fails to evaluate with its
  line and column: `error: tasks/x.typ:5:21: expected comma`.
