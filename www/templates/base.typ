// Show rules for content rendered inside the layout.
//
// The layout renders the page title as <h1>, so content headings start at <h2>.
// Each heading gets an id so the on-page anchors and cross-page #fragments
// resolve. A heading that carries a label takes the label as its id, so
// `= Write a template <where-a-template-lives>` answers to the name a link
// spells. A heading with no label takes a slug of its text.
//
// Each table sits in a `table-scroll` div, which components.css turns into a
// sideways scroll box on narrow screens. The home recipe table is the
// exception: at phone width its rows stack, so its words and code stay whole.

#import "../utils/tola.typ": to-string

#let slug(s) = {
  let t = lower(if type(s) == str { s } else { to-string(s) })
  let r = ""
  let prev-dash = true
  for c in t.clusters() {
    let ok = (c >= "a" and c <= "z") or (c >= "0" and c <= "9")
    if ok {
      r = r + c
      prev-dash = false
    } else if not prev-dash {
      r = r + "-"
      prev-dash = true
    }
  }
  if r.ends-with("-") { r = r.slice(0, r.len() - 1) }
  if r.starts-with("-") { r = r.slice(1) }
  r
}

#let heading-id(it) = if it.at("label", default: none) != none {
  str(it.label)
} else {
  slug(it.body)
}

#let base(body) = {
  // h1 is the page title (from the layout); content headings shift down one.
  show heading.where(level: 1): it => html.elem("h2", attrs: (
    id: heading-id(it),
  ))[#it.body]
  show heading.where(level: 2): it => html.elem("h3", attrs: (
    id: heading-id(it),
  ))[#it.body]
  show heading.where(level: 3): it => html.elem("h4", attrs: (
    id: heading-id(it),
  ))[#it.body]

  // The read-time counter skips a table by type. The marker states the same
  // contract in the HTML, so a later tool does not need to know Typst's types.
  show table: it => html.elem(
    "div",
    attrs: (class: "table-scroll", "data-readtime": "skip"),
    it,
  )

  body
}
