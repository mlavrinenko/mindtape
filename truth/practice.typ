// A declaration uses the pack's own name as a metadata label. Read the
// evaluated blocks, never the source spelling of a label or TOML table.
#let evidence(items, links) = {
  let files = (:)
  let claims = (:)
  let inside = false
  for item in items {
    if item.func() == heading {
      inside = item.body == [TO-BE]
    } else if item.has("label") {
      let name = str(item.label)
      if item.func() == metadata and name.starts-with("mindtape:") {
        assert(inside, message: name + ": declare the practice under TO-BE")
        assert(
          name not in claims,
          message: name + ": declare each practice once",
        )
        claims.insert(name, item.value)
      } else if (
        inside
          and item.func() == raw
          and item.block
          and name.starts-with("examples/")
      ) {
        assert(name not in files, message: "duplicate example: " + name)
        files.insert(name, item.text)
      }
    }
  }
  let examples = (:)
  for (pack, path) in claims {
    assert(
      type(path) == str,
      message: pack + ": specify the example or gap path",
    )
    if path.starts-with("examples/") {
      assert(
        path.match(
          regex(
            "^examples/[a-z0-9-]+/(?:[.]mindtape/config[.]toml|[a-z0-9-]+[.]toml|tasks/[a-z0-9-]+[.]typ)$",
          ),
        )
          != none,
        message: pack + ": use a project config, pack or task example",
      )
      assert(
        path in files,
        message: pack + ": show the labelled project file under TO-BE",
      )
      let source = files.at(path)
      assert(
        source.trim() != "",
        message: pack + ": show the project definition",
      )
      if path.ends-with(".toml") {
        let local = toml(bytes(source))
        assert(
          pack not in local.at("extends", default: ())
            and local
              .keys()
              .any(key => (
                key not in ("extends", "typst") and local.at(key) != (:)
              )),
          message: pack
            + ": show the project definition, not just built-in adoption",
        )
      }
      examples.insert(pack, (path, source + "\n"))
    } else {
      assert(
        links
          .flatten()
          .any(l => (
            l.kind == "depends-on"
              and l.task == path
              and l.note != none
              and l.note != []
              and l.note != ""
          )),
        message: pack
          + ": link the gap with depends-on and describe the missing capability in its note",
      )
    }
  }
  examples
}
