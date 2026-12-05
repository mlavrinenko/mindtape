// www/utils/canonical-field-notes.typ — one entry per field of the `mt ls
// --json` task record, keyed by the field's name.
//
// /schema/ builds its field table from www/generated/canonical-fields.json,
// which www/generate-facts.sh derives from the committed `task` schema, and
// reads each row's note and kind from here. `docs::facts` fails when the two
// key sets differ, so a field added to `CanonicalTask` fails the gate until
// this file covers it, and a note for a field the record dropped fails too.
//
// `kind` is `authored` when the task file writes the value, and `computed`
// when the file or the project derives it. The schema's own `(read-only)`
// marker covers most computed fields but not `file` or `collector_problems`,
// so the kind is stated here rather than parsed out of a description.

#import "site.typ": u

#let canonical-field-notes = (
  id: (
    kind: "computed",
    note: [The file #link(u("/concepts/#identity"))[stem], unless the task sets `id:`. `mt import` names the file as #link(u("/import-export/#round-trip"))[Import & export] says.],
  ),
  file: (
    kind: "computed",
    note: [The path from the project root, with `/` between folders on every platform, which the `path` filter field also reads. The table's `file` column shows the path from the working directory instead, in your platform's #link(u("/cli/#paths"))[separator].],
  ),
  title: (kind: "authored", note: [The only field a record must have.]),
  status: (
    kind: "authored",
    note: [`{name, date, note}`, or `null` when unset.],
  ),
  priority: (
    kind: "authored",
    note: [A number, a label, or a framework object.],
  ),
  difficulty: (
    kind: "authored",
    note: [A number or a label. A framework value prints as the framework's name.],
  ),
  estimate: (
    kind: "authored",
    note: [A map from unit to quantity. A `count(...)` unit contains the number it resolved to.],
  ),
  estimate_counts: (
    kind: "authored",
    note: [Each `count(...)` unit as `{count, queries, problem}`. Each query lists the files it matched as `files`, and `problem` says why the unit didn't resolve, or is `null`. `mt import` writes the unit back as the `count(...)` from `count` and `queries`, and ignores the rest.],
  ),
  links: (
    kind: "authored",
    note: [`[{task, kind, note}]`. `task` is the target's file name as the task wrote it, and `note` is `null` when the edge has no note.],
  ),
  waits_on: (
    kind: "authored",
    note: [The `checker:id` entries the task waits on outside the repo.],
  ),
  tags: (kind: "authored", note: [The tags written in the file.]),
  derived_tags: (
    kind: "computed",
    note: [The tags the task's folders give it.],
  ),
  why: (
    kind: "computed",
    note: [`[{stem, status, kind}]`: the unfinished tasks a blocked task waits on. A `waits-on` entry the checker hasn't cleared shows up as `{stem: entry, status: the checker's line, kind: "waits-on"}`. Empty unless the task waits on something, and always empty from `mt eval`, which reads one file.],
  ),
  children: (
    kind: "computed",
    note: [How many tasks point at this one in a `parent` link. `0` from `mt eval`.],
  ),
  progress: (
    kind: "computed",
    note: [Finished children over all children, from 0 to 1. `null` with no children.],
  ),
  due: (kind: "authored", note: [`YYYY-MM-DD`.]),
  start: (kind: "authored", note: [`YYYY-MM-DD`.]),
  reviewed: (kind: "authored", note: [`YYYY-MM-DD`.]),
  body: (
    kind: "authored",
    note: [The Typst source after `#show: task.with(...)`, which `mt import` writes back unchanged.],
  ),
  recur: (
    kind: "authored",
    note: [`{rule, anchor, until, count, materialize}`, or `null` for a task that doesn't #link(u("/recurring/"))[recur].],
  ),
  extras: (
    kind: "authored",
    note: [Each `x-<ns>` field, keyed by its name. A project-declared field such as `x-assignee` lives here, not at the top level.],
  ),
  derived: (
    kind: "computed",
    note: [Each #link(u("/rules/collectors/"))[collector]'s result, keyed by its name. `mt import` ignores it.],
  ),
  collector_problems: (
    kind: "computed",
    note: [Why a collector didn't produce a value, one message per failure. `mt check` reports each as a `Collector` violation at `derived.<name>`.],
  ),
)
