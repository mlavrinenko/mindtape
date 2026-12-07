# www/frameworks.jq — the jq program www/generate-facts.sh runs over the five
# framework packs in crates/mindtape/src/packs/, slurped as JSON by tomlq, to
# build frameworks.json. A sibling of www/gates.jq and www/sweep-flags.jq,
# split out for the same two reasons: a derivation with an argument to write
# does not belong in a shell string, and www/generate-facts.sh has no linecop
# budget to spend on one.
#
# Subject: the five built-in priority frameworks, each a pack that declares an
# `x-priority` record and a `priority` collector. /priority/ used to hand-type
# the five names, their input lists, and the shipped bands, so adding,
# renaming or re-ranging any of them shipped a page that still described the
# old one. Everything MECHANICAL is derived here — names, input names and types
# and bounds, the score formula, the category labels, the bands and the scale.
# What a formula MEANS stays prose, in www/utils/framework-notes.typ, because
# no source declares it.
#
# $packs names the files in the order the page argues them: ice, rice, wsjf,
# eisenhower, moscow — coarse to categorical. The order is an argument, not a
# glob, so a sixth pack does not silently join the table, and each framework's
# inputs keep the order its record declares, so the rendered table reads as
# `ice(impact:, confidence:, ease:)` does. Sorting either would make the page
# disagree with the DSL call it documents.
#
# Absent keys are emitted as null rather than omitted, so the Typst renderer
# branches on a value instead of on a key's existence: `min`/`max` are null for
# an enum input, `values` is null for anything but an enum, and `score` is null
# for a categorical framework. That last null is the fact the page reads to say
# which frameworks band a number and which classify into categories.

# The one `priority` collector a framework pack declares.
def collector:
  [ (.tasks.collectors // [])[] | select(.name == "priority") ];

# Every pack must declare an `x-priority` record and exactly one `priority`
# collector, and that collector must carry a formula and a display list. Checked
# here rather than trusted because the renderer cannot see the difference: a
# pack with neither shape renders a blank Score cell and reads as a finished
# page.
def check_shape:
  [ to_entries[]
    | .key as $i
    | .value as $pack
    | ($pack | collector) as $c
    | if ($c | length) != 1 then
        "  \($packs[$i]): needs exactly one `priority` collector"
      elif $pack.tasks.fields."x-priority" == null then
        "  \($packs[$i]): needs an `x-priority` record"
      elif ($c[0].query.formula // "") == "" then
        "  \($packs[$i]): the `priority` collector needs a `query.formula`"
      elif ($c[0].display // [] | length) == 0 then
        "  \($packs[$i]): the `priority` collector needs a `display` list"
      else empty end
  ]
  | if length > 0 then
      # Trailing newline for www/gates.jq's reason: `halt_error` writes its
      # string verbatim, so without one the message runs into the shell prompt.
      ("frameworks.jq: malformed framework packs:\n" + join("\n") + "\n")
      | halt_error(1)
    else empty end;

# A `display` entry's `value` is a glyph and a label, as in "🟢 low". The page
# renders them in separate columns, so split on the first space.
def mark: split(" ")[0];
def text: split(" ")[1:] | join(" ");

# A display entry's `when` pins one score (`value == 9`) or ends a range
# (`value <= 2`). The pinned form is what a categorical framework writes, and
# the range form is what a numeric one writes, so the operator is also the
# shape test below.
def bound: capture("value\\s*(?<op><=|==)\\s*(?<n>-?[0-9.]+)");

# The score a pinned entry names, or null for a range entry.
def pinned: (bound | select(.op == "==") | .n | tonumber);

# Each band's `min` and `max`, walked in display order: a range band starts one
# past the previous band's end, and a pinned band is one number.
def band_bounds($displays; $floor):
  reduce range(0; $displays | length) as $i
    ({ next: $floor, rows: [] };
     ($displays[$i].when | bound) as $b
     | ($b.n | tonumber) as $n
     | .rows += [{ min: (if $b.op == "==" then $n else .next end), max: $n }]
     | .next = ($n + 1))
  | .rows;

# A record property is either a table or the bare type name, as in
# `urgent = "boolean"`. Both reach the page as one row.
def input_rows:
  [ (.tasks.fields."x-priority".type.properties // {}) | to_entries[]
    | (.value | if type == "string" then { type: . } else . end) as $p
    | { name: .key,
        type: (if $p.enum != null then "enum"
               elif $p.type == "boolean" then "bool"
               else "number" end),
        min: $p.minimum,
        max: $p.maximum,
        values: $p.enum } ];

def category_rows($c):
  [ ($c.display // [])[]
    | { label: (.value | text),
        when,
        score: (.when | pinned),
        glyph: (.value | mark),
        color } ];

# The scale the score lands on, off the collector's `returns` and its display
# list. `integer` is the page's `int`, and `number` its `real`.
def scale($c):
  ($c.display // []) as $d
  | band_bounds($d; $c.returns.minimum) as $bounds
  | { kind: (if $c.returns.type == "integer" then "int" else "real" end),
      min: $c.returns.minimum,
      max: $c.returns.maximum,
      bands: [ range(0; $d | length)
               | { label: ($d[.].value | text),
                   min: $bounds[.].min,
                   max: $bounds[.].max,
                   glyph: ($d[.].value | mark),
                   color: $d[.].color } ] };

# A categorical framework pins each display entry to one score; a numeric one
# ends a range. The operator is the whole difference, so it is the test.
def categorical($c): all($c.display[]; (.when | bound).op == "==");

check_shape,
{ frameworks: [ to_entries[]
                | .key as $i
                | .value as $pack
                | ($pack | collector)[0] as $c
                | { name: $packs[$i],
                    score: (if categorical($c) then null else $c.query.formula end),
                    inputs: ($pack | input_rows),
                    categories: (if categorical($c) then category_rows($c) else [] end) } ],
  # The page's own example enables ICE, so the scale it prints is that pack's.
  scales: { priority: (.[0] | collector[0] | scale(.)) } }
