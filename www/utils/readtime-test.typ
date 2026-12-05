// www/utils/readtime-test.typ: the contract behind www/utils/readtime.typ.
//
// docs::check queries this file. A change that starts counting a table, a
// figure or a skim block, or that moves code into prose, fails the gate here
// before it can change a badge.

#import "/www/utils/readtime.typ": read-time, skim, skim-inline

#let prose = [one two three]
#assert(read-time(prose).prose == 3)
#assert(read-time(prose).code == 0)
#assert(read-time(prose).minutes == 1)

#let lookup = table(
  columns: 2,
  [one], [two],
  [three], [four],
)
#assert(read-time(lookup).prose == 0)
#assert(read-time(lookup).code == 0)
#assert(read-time(lookup).minutes == 0)

#let skimmable = [one #skim[two three four five]]
#assert(read-time(skimmable).prose == 1)

#let inline-skim = [one #skim-inline[two three]]
#assert(read-time(inline-skim).prose == 1)

// docs:hand-typed the counter fixture, not a quoted doc block
#let example = raw("one two three four", block: true)
#assert(read-time(example).prose == 0)
#assert(read-time(example).code == 4)
#assert(read-time(example).minutes == 1)

#let inline-example = [one #raw("two three") four]
#assert(read-time(inline-example).prose == 4)
#assert(read-time(inline-example).code == 0)

#let graphic = figure([one two three four])
#assert(read-time(graphic).prose == 0)

#let hidden = html.elem("div", attrs: ("aria-hidden": "true"), [one two three])
#assert(read-time(hidden).prose == 0)

#metadata("ok") <readtime-ok>
