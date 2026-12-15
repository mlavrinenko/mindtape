// What each condition function answers, keyed by the function's spelling. The
// /conditions/ page reads the names, arities and kinds from
// www/generated/condition-functions.json, which www/generate-facts.sh reads off
// `FUNCTIONS` in crates/mindtape/src/filter/condition.rs, so this dictionary
// holds only the meaning. `just docs::facts` fails on a name in that list with
// no entry here, and the page fails to build on the same gap.

#let condition-function-notes = (
  "on_branch": [Whether the current git branch matches the glob. `false` outside a git repository or on a detached `HEAD`.],
  "branch": [The current git branch name, or `none` outside a git repository or on a detached `HEAD`.],
  "tty": [Whether stdout is a terminal.],
  "stdin-tty": [Whether stdin is a terminal.],
  "today": [Today's date as a `datetime`, the day the filter language reads.],
  "format": [The `--format` value (`table`, `json`, `csv`, `path` or `path0`), or `""` outside a listing.],
  "env": [The process environment as a dictionary. Read a variable with `env.at("NAME", default: "")`.],
  "column": [The listing facts for the current column: `empty`, `contested`, `named` and `blocked`.],
)
