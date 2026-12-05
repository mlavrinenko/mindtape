// What each condition function answers, keyed by the function's spelling. The
// /conditions/ page reads the names, arities and kinds from
// www/generated/condition-functions.json, which www/generate-facts.sh reads off
// `FUNCTIONS` in crates/mindtape/src/filter/condition.rs, so this dictionary
// holds only the meaning. `just docs::facts` fails on a name in that list with
// no entry here, and the page fails to build on the same gap.

#let condition-function-notes = (
  "on_branch": [Whether the current git branch matches the glob. `false` outside a git repository or on a detached `HEAD`.],
  "tty": [Whether stdout is a terminal.],
  "stdin_tty": [Whether stdin is a terminal.],
  "env": [The environment variable, or `""` when it's unset.],
  "weekday": [Today's ISO weekday, from `1` (Monday) to `7` (Sunday).],
  "now": [Today's ISO date, the same date the filter language reads.],
  "format": [The `--format` value (`table`, `json`, `csv`, `path` or `path0`), or `""` outside a listing.],
  "nonempty": [Whether any cell in this column has text.],
  "contested": [Whether the rows have different values in this column. A blank cell counts as a value, and one row is never contested.],
  "named": [Whether the caller named this column in `--columns`, a view's `columns` or an `[[ls.rules]]` override.],
  "blocked": [Whether the listing contains a blocked task. The filter field `blocked` is about one task.],
)
