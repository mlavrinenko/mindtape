#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "refactor",
  title: "Render equations with native MathML",
  x-assignee: "agent",
  tags: ("www", "stateless"),
  links: () + edge("parent", "align-the-typst-cli-with-the-compiler-in-mt.typ"),
  status: done(2026, 12, 19),
)

== AS-IS

`www/templates/tola.typ` wraps equations in SVG frames and tracks whether each formula sits inside a figure. Typst emits MathML for HTML.

== TO-BE

Remove the frame helpers and their figure state. Check inline and display equations inside and outside figures in a temporary page. Inspect the math nodes and dark theme, verify the Markdown copy and run `just docs check`.

=== Results

Chromium rendered all four cases as MathML in both themes. The equations inherited the text color. All 73 Markdown copies passed. The test page needed a text alternative for Markdown because typlite emits SVG there with either HTML template.

== Out of scope

Keep the Markdown renderer and its checks unchanged.
