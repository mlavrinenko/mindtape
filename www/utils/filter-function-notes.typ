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
  "has": [The task has the field, or the field's list contains the value, its scalar equals it, or its dict has it as a key. `tags` and `estimate` read this way too.],
  "miss": [The task doesn't have the field.],
  "has_tag": [The task has the tag, written or #link(u("/derived-tags/"))[derived].],
  "has_link": [The task has a #link(u("/links/"))[`links:`] edge of that kind.],
  "contains": [The text appears in the title, the id or the body, ignoring case. `[ls] contains-fields` changes those fields. With fields named, the text appears in one of them, and `note` (every link note) and `tags` are searchable too.],
  "starts_with": [The named text field starts with the text, ignoring case. It takes exactly one field, with no default haystack.],
  "touches": [A commit that changed the repository-relative path carries the task in its trailer.],
  "matches": [The field's text matches the regex, unanchored. The pattern must be a literal: it is part of the rule, not the data.],
  "in_dict": [The value is a member of the named #link(u("/named-sets/#dictionaries"))[dictionary], under that dictionary's own `case`.],
  "word": [A word from the named dictionary, as a value. It belongs in a comparison, not in boolean position.],
  "changed": [How many distinct paths git reports changed in those states, inside the globs. A count, so it appears in a comparison.],
  "count": [How many loaded tasks match the expression. A count too.],
  "len": [How many items a list field contains. A missing field counts zero.],
  "count_paths": [How many distinct, normalized paths a `{ type = "array", items = "path" }` field has inside the path sets, which are globs or `@name` sets as in `changed()`.],
  "old": [The field's value before any `[[on.add]]` hook ran, read as a value. It can appear inside `matches()`, `word()` or `in_dict()`, and only an add hook's `when` has one. #link(u("/hooks/add/"))[Add hooks] lists the fields it refuses.],
  "date": [The date part of a date or timestamp field or literal, `YYYY-MM-DD`, so `date(modified) == status.date` matches a task whose file changed on the day the status records. A value that is neither is an error naming `date()`.],
  "stale": [The task wasn't reviewed in the last N days. With no `reviewed` date, its status date counts.],
)
