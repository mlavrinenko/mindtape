// What each default link kind means, keyed by the kind's spelling. The
// /links/ page reads the kinds and their rules (`max`, `blocking`, `acyclic`)
// from www/generated/link-kinds.json, which www/generate-facts.sh reads off
// `default_kinds()` from the `mindtape:links` pack, so this dictionary has
// only the meaning and never restates a rule the code defines. `just
// docs::facts` fails on a kind in that list with no entry here, and the
// page fails to build on the same gap.

#import "site.typ": u

#let link-kind-notes = (
  "depends-on": [This task can't start until the target finishes.],
  "parent": [This task is part of the target.],
  "recurred-from": [The target is the previous occurrence of this recurring task. This default kind holds the `recurrence` role. `mt recur` walks and writes it unless the config binds another kind to the role. See #link(u("/recurring/"))[Recurring tasks].],
  "supersedes": [This task replaces the target.],
  "duplicates": [This task is the same work as the target.],
  "related": [The edge connects the two tasks. It needs a note that says how.],
)
