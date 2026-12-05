// www/utils/schema-ref.typ — render a committed JSON Schema under
// schema/output/ as a table, so a page states a key or an output by reading
// the schema rather than by repeating it.
//
// `mt schema --check` holds every file here to the Rust types, and the docs
// gate fails when a page points at a schema URL with no file. A table built
// from these files therefore cannot drift from the binary: a renamed key, a
// new output or a new version changes the table on the next build.

// Step through what a property points at to the object that holds its keys:
// a `$ref` to its def, an array to its items, an optional (`anyOf` with
// `null`) to its one non-null branch, a map (an object with no properties of
// its own) to its value schema.
#let schema-target(schema, node) = {
  let n = node
  for _ in range(8) {
    if "$ref" in n {
      n = schema.at("$defs").at(n.at("$ref").split("/").last())
    } else if "items" in n {
      n = n.items
    } else if "anyOf" in n {
      n = n.anyOf.find(b => b.at("type", default: none) != "null")
    } else if (
      "properties" not in n
        and type(n.at("additionalProperties", default: false)) == dictionary
    ) {
      n = n.additionalProperties
    } else { break }
  }
  n
}

// A description is a doc comment, wrapped at a fixed column with blank lines
// between paragraphs. Each paragraph is evaluated as Typst markup, so a
// backtick span renders as code. Its lines are joined first, because a wrap
// inside a backtick span would print as a line break in the code.
#let schema-desc(desc) = {
  if desc == none { return [] }
  desc
    .split("\n\n")
    .map(p => eval(p.split("\n").join(" "), mode: "markup"))
    .join(parbreak())
}

// The JSON type a property holds, with `null` dropped from a union so an
// optional key reads as its one real type.
#let _type-name(schema, prop) = {
  let t = prop.at("type", default: none)
  if t == none { t = schema-target(schema, prop).at("type", default: none) }
  if t == none { return [] }
  if type(t) == array { t = t.filter(x => x != "null") }
  if type(t) == array { t = t.join(" or ") }
  raw(t)
}

// The node a dotted path names, with every step before the last resolved
// through `schema-target`. An unknown segment panics, so a renamed key fails
// the docs build instead of rendering a blank cell.
#let _walk(schema, path) = {
  let node = schema
  if path != "" {
    for seg in path.split(".") {
      node = schema-target(schema, node)
      if "properties" not in node or seg not in node.properties {
        panic("schema-ref: unknown schema path: " + path)
      }
      node = node.properties.at(seg)
    }
  }
  node
}

// The keys a set of objects take, read from the schema: the dotted path, the
// type, and the key's own doc comment. `paths` is a list of dotted paths from
// the schema root, `""` for the root itself, so one table can cover a nested
// object beside its parent.
#let schema-keys-table(schema, paths) = {
  let rows = ()
  for path in paths {
    let obj = schema-target(schema, _walk(schema, path))
    if "properties" not in obj {
      panic("schema-ref: " + path + " has no keys of its own")
    }
    for (key, prop) in obj.properties.pairs() {
      rows.push((
        raw(if path == "" { key } else { path + "." + key }),
        _type-name(schema, prop),
        schema-desc(prop.at(
          "description",
          default: schema-target(schema, prop).at("description", default: none),
        )),
      ))
    }
  }
  table(
    columns: (auto, auto, 1fr),
    table.header([Key], [Type], [Meaning]),
    ..rows.flatten(),
  )
}

// The shapes a union takes, one row each: the branch's own doc comment, its
// type, and the keys it carries. A page that names a union's branches in prose
// goes stale when a branch moves. This reads them, so a new branch appears and
// a dropped one disappears.
#let schema-union-table(schema, path) = {
  let node = _walk(schema, path)
  // Resolve a `$ref`, an array or a map, but stop at the union itself.
  for _ in range(8) {
    if "anyOf" in node { break }
    if "$ref" in node {
      node = schema.at("$defs").at(node.at("$ref").split("/").last())
    } else if "items" in node {
      node = node.items
    } else if (
      "properties" not in node
        and type(node.at("additionalProperties", default: false)) == dictionary
    ) {
      node = node.additionalProperties
    } else { break }
  }
  if "anyOf" not in node {
    panic("schema-ref: " + path + " is not a union")
  }
  let rows = node.anyOf.map(b => {
    let t = schema-target(schema, b)
    let keys = if "properties" in t {
      t.properties.keys().map(raw).join(", ")
    } else { [] }
    (
      schema-desc(b.at("description", default: t.at(
        "description",
        default: none,
      ))),
      _type-name(schema, b),
      keys,
    )
  })
  table(
    columns: (1fr, auto, 1fr),
    table.header([Shape], [Type], [Keys]),
    ..rows.flatten(),
  )
}

// Every machine output, its version and the command that prints it. `outputs`
// is www/generated/schema-outputs.json, derived from the files under
// schema/output/. `commands` maps each output name to the command markup, and
// the two sets must match exactly: a new output, or a dropped one, fails the
// build until this page's map agrees. The version comes from the file name, so
// a bump needs no edit here.
#let schema-outputs-table(outputs, commands) = {
  let names = outputs.map(o => o.name)
  let missing = names.filter(n => n not in commands)
  let extra = commands.keys().filter(n => n not in names)
  if missing.len() > 0 or extra.len() > 0 {
    panic(
      "schema-ref: schema/output/ holds ("
        + names.join(", ")
        + ") and this page names ("
        + commands.keys().join(", ")
        + "); add or drop the row",
    )
  }
  table(
    columns: (auto, auto, auto, 1fr),
    table.header([Schema], [Version], [Command], [Holds]),
    ..outputs
      .map(o => (
        raw(o.name),
        raw(str(o.version)),
        commands.at(o.name),
        schema-desc(o.description),
      ))
      .flatten(),
  )
}
