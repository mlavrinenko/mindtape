// Generation 2: it imports the live goal-calls.typ, so a new goal changes what
// the check demands of an open task. A task that must not move pins
// generation 1.
#import "/truth/prelude/1/lib.typ": *
#import "/truth/goal-calls.typ": *

// Project-side shorthand over the shared `edge` helper. The shared package
// ships no named link helpers; each project decides which shortcuts its own
// tasks may use.
#let depends-on(..args) = edge("depends-on", ..args)
#let parent(..args) = edge("parent", ..args)
#let recurred-from(..args) = edge("recurred-from", ..args)
#let supersedes(..args) = edge("supersedes", ..args)
#let duplicates(..args) = edge("duplicates", ..args)
#let related(..args) = edge("related", ..args)
