// What each filter vocabulary name means. The /filters/ page reads the names
// and arities from www/generated/filter-functions.json, which
// www/generate-facts.sh reads off the filter vocabulary. `just docs::facts`
// fails on a name in that list with no entry here, and the page fails to build
// on the same gap.

#import "site.typ": u

#let filter-function-notes = (
  "ready": [An open task whose dependencies of configured `blocking` kinds (`depends-on` by default) are terminal and whose `waits-on` checkers all pass.],
  "blocked": [An open task with an unfinished dependency of a configured `blocking` kind (`depends-on` by default), including a missing one, or with a checker that still waits or can't tell.],
  "terminal": [The task's status is terminal. `task.terminal` reads the same boolean.],
  "exists": [Inside `head(...)`, `staged(...)` or `worktree(...)` in a #link(u("/commit-rules/scope/#task-scope"))[task-scope commit rule]: that state includes the task's file. Any other filter refuses it.],
  "in_view": [The named #link(u("/named-sets/"))[view]'s filter matches. `@name` is shorthand.],
  "touches": [Git history, not Typst. A commit changing the repository-relative path carries the task in its trailer. `mt` caches the history index in `.mindtape/cache/` until `HEAD` or the trailer key changes.],
  "changed": [Git state, not Typst. How many distinct paths git reports changed in those states, inside the globs. `mt` reads git status once per command and counts from the literal arguments.],
  "count_paths": [How many distinct, normalized paths a `{ type = "array", items = "path" }` field has inside the path sets, which are globs or `@name` sets as in `changed()`. `mt` counts each task's derived paths, and a missing field counts zero.],
  "old": [The field's value before any `[[on.add]]` hook ran. Only an add hook's `when` has one. `old("status")` reads the status name, and `old("tags")` reads the tags joined as text. #link(u("/hooks/add/"))[Add hooks] lists the refused fields.],
  "date": [The day part of a date or timestamp value, or `none` for `none`. Compare it with `datetime(year: 2026, month: 12, day: 31)`, `date(now())` or `status.date`. `date(modified) == status.date` matches a task whose file changed on the day the status records. A value that is neither is an error.],
  "stale": [A filter prelude word rather than a Typst builtin. It matches a task whose `reviewed` date, or else its status date, is more than N days before the pinned day. A task with neither date is stale. It tests dates only, so terminal tasks match too. The argument is one whole number.],
  "now": [The current local instant, a `datetime`. `date(now())` and `datetime.today()` read its day.],
  "ago": [A local instant or date a duration before the pinned clock. `"3 hours"` subtracts from the instant; `"1 day"` or `"1 week"` returns midnight of that earlier day. Units are seconds, minutes, hours, days and weeks.],
  "status": [The task's status dict with `name`, `date`, `note` and `index`, or `none`. Compare a part, as in `status.name == "wip"`. A bare `status == "wip"` compares the dict and holds false.],
  "status_date": [The date of the status stamp, or `none`.],
  "status_note": [The note of the status stamp, or `none`.],
  "status_index": [The status's 0-based position in the legend, as a number, or `none`.],
  "tasks": [The loaded set as an array of task records. Read it with `.filter`, `.map`, `.len`, `.any` and `.all`. An expression that sees one task refuses it.],
  "title": [The task's human-readable title.],
  "id": [The task's identity, the file stem unless overridden.],
  "start": [The task's start date, or `none`.],
  "reviewed": [The task's last re-affirmation date, or `none`.],
  "modified": [The task file's local modification timestamp, or `none`. `date(modified)` gives its day.],
  "path": [The task file's project-root-relative path with `/` separators.],
  "dir": [The folder part of `path`, empty in a root itself.],
  "depth": [The folder nesting depth under the root.],
  "topo": [The task's level in the dependency graph of configured `blocking` kinds.],
  "blocks": [How many unfinished tasks transitively wait on this one through configured `blocking` kinds.],
  "children": [How many tasks carry an edge of the `hierarchy`-role kind (`parent` by default) to this one.],
  "progress": [The finished share of `children`, from 0 to 1, or `none` with no children.],
  "tags": [The task's authored and folder-derived tags as an array of text. `"tag" in tags` tests membership and `tags.len()` counts them.],
  "links": [The task's typed relation edges as an array of dicts with `task`, `kind`, `note` and the derived read-only `path`. `path` is the resolved target's path from the project root, with `/` separators, or `none` when the target is missing or external or the expression has no task set. `links.len()` counts them and `links.any(l => l.kind == "depends-on")` tests a kind.],
  "estimate": [The task's estimate as a dict of unit to quantity, empty when none. `estimate.at("files", default: 0)` reads one unit and `"files" in estimate` tests it.],
  "body": [The task's prose after the `task.with(...)` marker, as text.],
  "note": [The task's link notes joined as one text.],
  "derived": [The dict of values `[[tasks.collectors]]` computed for the task. A collector whose `when` excluded the task reads `none`.],
)
