// docs/src/contributing/docs-site-build.typ renders
// docs/contributing/docs-site-build.md through docs/generate-md.sh (typlite;
// docs/src/lib.typ lists the constraints).
//
// `--clean` is a flag in .just/docs.just. generated-docs.typ covers the other
// render path, the typlite Markdown sources.
#import "../lib.typ": doc-title, just

#metadata((
  output: "docs/contributing/docs-site-build.md",
)) <mindtape-md>

#doc-title[The docs site build]

Why #just.docs-build() and #just.docs-check() rebuild the site under
`www/content/` from scratch every time, and how they write each page's
Markdown copy.

= A clean build on every run

Both recipes pass `--clean` to `tola build`. tola doesn't track a `json()`
read as a page dependency, so an incremental build can keep a page's old HTML
after the generated fact it reads changes. Any page that reads a generated
fact can be stale, and #just.docs-check() would then validate HTML that no
current source produces. With `--clean`, every page recompiles on every
build.

#just.docs-serve() keeps the incremental build. It isn't a gate, and a full
rebuild on each keystroke would make hot reload useless.

= The hidden enhance stylesheet

tola writes its own `enhance-*.css` under `.tola/` and links it from every page.
`www/post-build.sh` removes that link from the built HTML and deletes the
directory. The rules the site depends on live at the end of
`www/assets/styles/main.css`. Both build recipes run the script after
`tola build` and before pagefind indexes the pages. A static capture tool that
refuses hidden paths can then read the page.

= The Markdown copies and llms.txt

After `tola build`, `www/generate-md.sh` renders every page a second time with
typlite and `--input markdown=1`, into `index.md` beside the page's
`index.html`. An agent reads the copy at a fraction of the HTML's bytes. The
same script writes `llms.txt` at the site root, in the
#link("https://llmstxt.org")[llmstxt.org] format: each `NAV` group's pages with
their summaries, and a command page under the CLI entry. The Pages workflow
deploys what #just.docs-check() builds. That deployment includes the copies
beside the HTML.

`www/utils/mode.typ` reads the flag. In that mode `page.typ` renders the
title, the summary and the body without tola's wrapper, and `u()` links to
the other pages' copies by full URL. Each `ui.typ` component has a Markdown
branch, because typlite drops a `div` or a `span` together with its content.
A table whose cells hold paragraphs or lists has no Markdown form, so
`cli-ref.typ` lists a command's arguments instead.

The script fails the build on a page typlite can't render or on an HTML tag
typlite wrote outside a code block. It also fails on a link to a copy that
doesn't exist. So if your page uses a new `html.elem`, give it a Markdown
branch, or the build fails. The header's Markdown link is a full URL too, because
`tola validate` checks a site path against its own page list, which holds no
`.md` file.

= Read time

`www/utils/readtime.typ` counts the words in a page body, and `layout.typ`
shows the estimate under the page's lede. Prose counts at 200 words a minute,
and block code at 100. The counter skips tables, figures, equations, terminal
captures, diagrams and LSP demos, because a reader looks those up rather than
reads them end to end.

Wrap any other section a reader skims in `#skim[...]`. The section stays
visible, searchable and in the page's contents list, but doesn't add words.
`www/utils/readtime-test.typ` pins the counter's rules, and #just.docs-check()
runs it.
