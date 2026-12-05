// www/utils/slices.typ — the shared half of a docs page whose blocks are
// slices of a checked example fixture.
//
// www/generate-examples.sh writes one fact per fixture under www/generated/
// (its shape: {root, slices: {id: {file, code}}}), and the page declares the
// ids it quotes. `checked-slices` asserts the two sets match exactly, in both
// directions. An id missing from the fact fails the render (the fix the
// message names can be either side). A slice the page does not quote fails
// too, because a page that silently drops a form is the drift this mechanism
// exists to prevent. `render-slices` builds the annotated block from the same
// fact, so the comment prefix and the code stay one string.

#let checked-slices(fact, name, expected) = {
  let got = fact.slices.keys()
  if not (
    expected.all(id => id in fact.slices) and got.len() == expected.len()
  ) {
    panic(
      "www/generated/"
        + name
        + ".json slices ("
        + got.join(", ")
        + ") do not match this page's list ("
        + expected.join(", ")
        + "); regenerate the docs and fix whichever side moved",
    )
  }
  fact.slices
}

// Each part is (slice id, one-line note), and the note lands as a comment
// above the real lines — so the block reads as an annotated file and every
// code line in it is still the fixture's own. `comment` is the host language's
// line-comment marker: `//` for a Typst task slice, `#` for a config one, so
// the annotation is legal in the block's own `lang`.
#let render-slices(slices, parts, comment: "//") = (
  parts
    .map(p => {
      let s = slices.at(p.at(0))
      comment + " " + s.file + ": " + p.at(1) + "\n" + s.code
    })
    .join("\n\n")
)

// One fact's slices as a fenced block: the page names the fact, the ids it
// quotes, and one note per id. `checked-slices` still asserts the whole key
// set, so a slice the fixture gains fails this page until the page shows it.
#let slice-block(fact, ids, parts, lang: "toml", comment: "#") = {
  let slices = checked-slices(json("../generated/" + fact + ".json"), fact, ids)
  raw(render-slices(slices, parts, comment: comment), lang: lang, block: true)
}
