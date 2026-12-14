// What each filter function matches, keyed by the function's spelling. The
// /filters/ page reads the names and arities from
// www/generated/filter-functions.json, which www/generate-facts.sh reads off
// the registry in crates/mindtape/src/filter/eval.rs, so this dictionary holds
// only the meaning. `just docs::facts` fails on a name in that list with no
// entry here, and the page fails to build on the same gap.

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
)
