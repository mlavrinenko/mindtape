// www/utils/recipes.typ — the config block each page in the Recipes nav group
// shows.
//
// Each `# docs:slice api-service/<id>` block in examples/api-service's config
// is one recipe, and the page at /<id>/ shows it. checked-slices fails the
// build when the slice ids and the group's routes differ, so a slice cannot
// ship without its page, nor a page without its slice. /tie-work-to-goals/ is
// the exception: it renders examples/goals, which owns the current marker
// recipe, so its block comes from goals-config.json.

#import "site.typ": NAV, REPO
#import "slices.typ": checked-slices

#let _route-ids = (
  NAV
    .find(group => group.title == "Recipes")
    .at("items")
    .map(route => route.trim("/"))
)

// examples/goals holds the goal recipe now, so api-service no longer carries
// a slice for it.
#let _api-ids = (
  _route-ids.filter(id => id != "tie-work-to-goals")
    + (
      "split-oversized-tasks-source",
    )
)
#let _api-slices = checked-slices(
  json("../generated/api-service-config.json"),
  "api-service-config",
  _api-ids,
)
#let _goals-slices = checked-slices(
  json("../generated/goals-config.json"),
  "goals-config",
  ("tie-work-to-goals",),
)

#let _slices = _api-slices + _goals-slices

// The slice of recipe `id`, under a link to the file it comes from. `before`
// and `after` are TOML text the block shows above and below the slice;
// `after-slice` names a second slice of the same fact instead, so a block that
// spans two tables stays sourced.
#let recipe-config(id, before: none, after: none, after-slice: none) = {
  let slice = _slices.at(id)
  let tail = if after-slice == none { after } else {
    _slices.at(after-slice).code
  }
  let code = (before, slice.code, tail).filter(part => part != none).join("\n")
  par(link(REPO + "/blob/main/" + slice.file, raw(slice.file)))
  raw(code, lang: "toml", block: true)
}

// www/generate-packs.sh copies the mindtape:tasks pack here verbatim.
#let _pack-text = read("../generated/packs/tasks.toml")
#let _pack = toml(bytes(_pack-text))

// The lines of the pack's rule `name`, as written in the pack. A rule runs
// from the `[[...]]` header above its `name` to the first blank line.
#let _pack-rule-lines(name) = {
  let lines = _pack-text.split("\n")
  let at = lines.position(line => line == "name = \"" + name + "\"")
  assert(at != none, message: "mindtape:tasks has no rule " + name)
  let start = at
  while not lines.at(start).starts-with("[[") { start -= 1 }
  let end = at
  while end < lines.len() and lines.at(end) != "" { end += 1 }
  lines.slice(start, end)
}

// The pack's rule `name` as TOML text, under a comment that says where it
// comes from, for a recipe whose slice reads a rule the pack ships.
#let pack-rule(name) = (
  (
    "# The mindtape:tasks pack ships this rule. Without the pack, add it yourself.",
    .._pack-rule-lines(name),
    "",
  ).join("\n")
)

// The pack's rules named in `names`, as written in the pack and commented
// out, under a line that counts the rest.
#let pack-excerpt(names) = {
  let total = (
    _pack.tasks.rules.len()
      + _pack.tasks.body.headers.rules.len()
      + _pack.tasks.body.content.rules.len()
      + _pack.commits.rules.len()
  )
  let lines = (
    "As if you wrote these rules yourself, plus "
      + str(total - names.len())
      + " more:",
    ..names.map(name => ("", .._pack-rule-lines(name))).flatten(),
  )
  lines.map(line => if line == "" { "#" } else { "# " + line }).join("\n")
}

// This repo's own config, which runs the same kind of rule on its backlog.
#let own-config = link(
  REPO + "/blob/main/.mindtape/config.toml",
  raw(".mindtape/config.toml"),
)
