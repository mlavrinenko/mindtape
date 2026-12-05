// www/utils/readtime.typ: the read-time estimate for a docs page.
//
// The page body is Typst content, so this walk counts the nodes that a
// reader reads and skips the ones a reader looks up. Text, headings, lists,
// links and callouts count as prose. A block raw is a code example and counts
// at a slower rate. A table, figure or equation is a lookup surface, and so is
// any subtree marked with `#skim[...]` or a `data-readtime="skip"` attribute.
//
// The estimate is intentionally simple: a page cannot promise a reading
// speed, and a badge that wobbles with every typo is worse than a stable
// approximation. Both rates are parameters so the fixture can pin them.

#import "mode.typ": MARKDOWN

#let _words(s) = s.split().len()

// One page's estimate: minutes rounded up, with the word counts kept so a
// gate can assert the classification without depending on the rates.
#let read-time(body, prose-wpm: 200, code-wpm: 100) = {
  let walk(it, acc) = {
    if type(it) == str {
      return (prose: acc.prose + _words(it), code: acc.code)
    }
    if type(it) != content { return acc }

    // A block raw is an example. An inline raw is part of the sentence
    // around it, so it stays prose.
    if it.func() == raw {
      let n = _words(it.text)
      return if it.at("block", default: false) {
        (prose: acc.prose, code: acc.code + n)
      } else {
        (prose: acc.prose + n, code: acc.code)
      }
    }

    // A table, a figure or an equation is data a reader searches, not a
    // passage a reader reads.
    if it.func() == table or it.func() == figure or it.func() == math.equation {
      return acc
    }

    // An HTML component can carry the skip mark itself, as a terminal
    // capture or a graph does. A hidden or non-text surface adds nothing.
    let tag = it.at("tag", default: "")
    if tag in ("script", "style", "svg") { return acc }
    let attrs = it.at("attrs", default: (:))
    if attrs.at("data-readtime", default: none) == "skip" { return acc }
    if attrs.at("aria-hidden", default: none) == "true" { return acc }

    let fields = it.fields()
    let acc = if "text" in fields and type(fields.text) == str {
      (prose: acc.prose + _words(fields.text), code: acc.code)
    } else {
      acc
    }
    if "body" in fields { acc = walk(fields.body, acc) }
    if "children" in fields and type(fields.children) == array {
      for child in fields.children { acc = walk(child, acc) }
    }
    acc
  }

  let acc = walk(body, (prose: 0, code: 0))
  let total = acc.prose + acc.code
  (
    minutes: if total == 0 {
      0
    } else {
      calc.max(1, calc.ceil(acc.prose / prose-wpm + acc.code / code-wpm))
    },
    prose: acc.prose,
    code: acc.code,
  )
}

// A block that stays on the page and in the search index but adds no words
// to the estimate. The Markdown copy keeps the body, because the marker has
// no Markdown form and the copy does not carry a read-time badge.
#let skim(body) = if MARKDOWN {
  body
} else {
  html.elem(
    "div",
    attrs: (class: "skim", "data-readtime": "skip"),
    body,
  )
}

// The inline form, for a phrase inside a paragraph. It keeps the paragraph a
// paragraph, so prose styles do not depend on whether the phrase is counted.
#let skim-inline(body) = if MARKDOWN {
  body
} else {
  html.elem(
    "span",
    attrs: (class: "skim", "data-readtime": "skip"),
    body,
  )
}
