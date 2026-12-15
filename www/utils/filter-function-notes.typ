// What each filter vocabulary name means. The /filters/ page reads the names
// and arities from www/generated/filter-functions.json, which
// www/generate-facts.sh reads off the filter vocabulary. `just docs::facts`
// fails on a name in that list with no entry here, and the page fails to build
// on the same gap.

#import "site.typ": u

#let filter-function-notes = (
  "ready": [The task has no unfinished `depends-on` target.],
  "blocked": [The task waits on an unfinished `depends-on` target.],
  "terminal": [The task's status is terminal.],
  "exists": [Inside `head(...)`, `staged(...)` or `worktree(...)` in a #link(u("/commit-rules/scope/#task-scope"))[task-scope commit rule]: the commit state includes the task's file. Any other filter refuses it.],
  "in_view": [The named #link(u("/named-sets/"))[view]'s filter matches.],
  "touches": [A commit that changed the repository-relative path carries the task in its trailer.],
  "changed": [How many distinct paths git reports changed in those states, inside the globs. A count, so it appears in a comparison.],
  "count_paths": [How many distinct, normalized paths a `{ type = "array", items = "path" }` field has inside the path sets, which are globs or `@name` sets as in `changed()`.],
  "old": [The field's value before any `[[on.add]]` hook ran, read as a value. Only an add hook's `when` has one. #link(u("/hooks/add/"))[Add hooks] lists the fields it refuses.],
  "date": [The date part of a date or timestamp field or literal, `YYYY-MM-DD`, so `date(modified) == status.date` matches a task whose file changed on the day the status records. A value that is neither is an error naming `date()`.],
  "stale": [The task wasn't reviewed in the last N days. With no `reviewed` date, its status date counts.],
  "now": [The current local instant, a `datetime`. `date(now())` is its day.],
  "ago": [A local date or timestamp a duration before the current pinned clock.],
  "status": [The task's status record, or `none`. Compare its `name`, `date`, `note` or `index` part.],
  "status_date": [The status entry's date, or `none`.],
  "status_note": [The status entry's note, or `none`.],
  "status_index": [The status entry's 0-based position in the legend, or `none`.],
  "tasks": [The whole loaded set as an array of task records.],
  "title": [The task's human-readable title.],
  "id": [The task's identity, the file stem unless overridden.],
  "start": [The task's start date, or `none`.],
  "reviewed": [The task's last re-affirmation date, or `none`.],
  "modified": [The task file's local modification timestamp, or `none`.],
  "path": [The task file's project-root-relative path with `/` separators.],
  "dir": [The folder part of `path`, empty in a root itself.],
  "depth": [The folder nesting depth under the root.],
  "topo": [The task's level in the dependency graph.],
  "blocks": [How many unfinished tasks transitively wait on this one.],
  "children": [How many tasks carry a `parent` edge to this one.],
  "progress": [The finished share of `children`, from 0 to 1, or `none` with no children.],
  "tags": [The task's authored and folder-derived tags as an array.],
  "links": [The task's typed relation edges as an array of records with `task`, `kind` and `note`.],
  "estimate": [The task's estimate as a dict of unit to quantity.],
  "body": [The task's prose after the `task.with(...)` marker.],
  "note": [The task's link notes joined as one text.],
  "derived": [The dict of values `[[tasks.collectors]]` computed for the task.],
)
