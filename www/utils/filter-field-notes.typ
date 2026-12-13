// What each filter field holds, keyed by the name a filter writes, in the
// order the /filters/ page lists them. The page reads which fields exist and
// which sort from www/generated/filter-fields.json, which www/generate-facts.sh
// builds from `FIELDS` in crates/mindtape/src/model/fields.rs plus every
// `[tasks.fields]` declaration, so a note here never says whether its field
// sorts.
//
// A key that isn't in that list, such as `estimate`, is a field only a filter
// reads, and the page says it doesn't sort. A field in the list with no note
// here fails the page build. Consecutive fields with the same note share a row.

#import "site.typ": u

#let filter-field-notes = (
  "status": [The status name. It sorts by position in the #link(u("/statuses/"))[status legend].],
  "status.name": [The name of the status stamp, sorted alphabetically.],
  "status.date": [The ISO date of the status stamp.],
  "status.note": [The note of the status stamp.],
  "status.index": [The status's 0-based position in the legend, as a number. A status outside the legend has none.],
  "x-kind": [Text. A #link(u("/config/"))[declared field], whose values `[tasks.fields.x-kind]` sets.],
  "x-assignee": [Text. A #link(u("/config/"))[declared field], whose value names a project actor the config declares.],
  "x-difficulty": [A number. A #link(u("/config/"))[declared field], whose `[tasks.fields.x-difficulty]` sets the scale.],
  "x-due": [A date, as in `x-due < now()`, which reads `now()` as today. A #link(u("/config/"))[declared field], whose `[tasks.fields.x-due]` sets the type. A `format = "date-time"` makes it a timestamp, compared as an instant.],
  "x-goals": [The goal ratings a milestone records, keyed by goal name, as in `x-goals.product.effect`.],
  "x-priority": [The ICE estimates a task records, keyed by leaf, as in `x-priority.impact`.],
  "title": [Text.],
  "id": [Text.],
  "start": [ISO dates, as in `start < now()`, which reads `now()` as today.],
  "reviewed": [ISO dates, as in `start < now()`, which reads `now()` as today.],
  "modified": [The task file's modification time as a local ISO timestamp, `YYYY-MM-DDTHH:MM:SS`, compared as a date: `modified >= now()` is today, `modified >= ago("1 day") && modified < now()` is yesterday, and `date(modified)` reads the day.],
  "path": [The task file's path from the project root, with `/` on every platform.],
  "dir": [The folder part of `path`, from the project root with `/` on every platform. Empty only for a task at the project root itself.],
  "depth": [How many folders deep the file sits under its root, 0 in the root itself.],

  "topo": [The task's place in the dependency graph, described below.],
  "blocks": [The task's place in the dependency graph, described below.],
  "children": [The number of #link(u("/links/"))[`parent`] children.],
  "progress": [The finished share of the children, from 0 to 1. A task with no children has none.],
  "estimate.<unit>": [One #link(u("/estimates/"))[estimate] unit, as a number.],
  "estimate": [The estimate dict. Only `has()` and `miss()` read it, as in `has(estimate, "days")`.],
  "tags": [The written and derived tags, as text. `has(tags, "frontend")` reads one, `len(tags)` counts them, `contains` searches them, and `--sort tags` orders by the joined text.],
  "links": [The task's typed #link(u("/links/"))[edges], one record per edge carrying `task`, `kind` and `note`. `len(links)` counts them, and `has(links)` tests that there are any. A text call and a comparison refuse an edge list. Test one kind with `has_link("kind")`.],
)
