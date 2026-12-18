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
  "status": [The task's status dict, or `none`. Read its parts as `status.name`, `status.date`, `status.note` and `status.index`. `--sort status` orders by position in the #link(u("/statuses/"))[status legend].],
  "status.name": [The status's lifecycle name, as in `status.name == "wip"`. It sorts alphabetically.],
  "status.date": [The date the task entered its status, as a date, or `none`.],
  "status.note": [The status stamp's note, or `none`.],
  "status.index": [The status's 0-based position in the legend, as a number. A status outside the legend has none.],
  "x-kind": [Text. A #link(u("/config/"))[declared field], whose values `[tasks.fields.x-kind]` sets.],
  "x-assignee": [Text. A #link(u("/config/"))[declared field] that references a project actor the config declares.],
  "x-difficulty": [A number. A #link(u("/config/"))[declared field], whose `[tasks.fields.x-difficulty]` sets the scale.],
  "x-due": [A date, as in `x-due != none and x-due <= date(now())`. A #link(u("/config/"))[declared field], typed by `[tasks.fields.x-due]`. A `format = "date-time"` makes it an instant compared with `now()`.],
  "x-goals": [The goal ratings a milestone records, keyed by goal name, as in `x-goals.product.effect`. A key test reads `x-goals != none and "product" in x-goals`.],
  "x-priority": [The ICE estimates a task records, keyed by leaf, as in `x-priority.impact`.],
  "title": [Text.],
  "id": [Text.],
  "start": [A date, or `none`, as in `start == none or start <= date(now())`.],
  "reviewed": [A date, or `none`. `stale(N)` reads it first.],
  "modified": [The task file's local modification timestamp, or `none`. Compare it as an instant with `now()` or clock-unit `ago()`, and read its day with `date(modified)`: `date(modified) == status.date` matches a file changed the day its status records.],
  "path": [The task file's path from the project root, with `/` on every platform.],
  "dir": [The folder part of `path`, from the project root with `/` on every platform. Empty only for a task at the project root itself.],
  "depth": [How many folders deep the file sits under its root, 0 in the root itself.],
  "topo": [The task's dependency-graph level: 0 with no dependency of a configured `blocking` kind in the loaded set, else one above its deepest. #link(u("/filters/functions/"))[Functions in depth] describes it and `blocks`.],
  "blocks": [How many open tasks wait on this one through configured `blocking` kinds, directly or through others.],
  "children": [The number of tasks whose #link(u("/links/"))[hierarchy-role] edge points at this one (`parent` by default).],
  "progress": [The finished share of the children, from 0 to 1. A task with no children has `none`.],
  "estimate": [The estimate dict of unit to quantity, empty when the task has none. Read one with `estimate.at("src-files", default: 0)` and test one with `"src-files" in estimate`.],
  "tags": [The written and derived tags as an array of text. `"frontend" in tags` tests membership, `tags.len()` counts them, `tags.contains("front")` tests an item, and `--sort tags` orders by joined text.],
  "links": [The task's typed #link(u("/links/"))[edges] as an array of dicts with `task`, `kind`, `note` and the derived read-only `path`. `path` is the resolved target's path from the project root, with `/` separators, or `none` when the target is missing or external or the expression has no task set. `links.len()` counts them and `links.any(l => l.kind == "depends-on")` tests a kind.],
)
