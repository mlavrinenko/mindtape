// docs/src/contributing/docs-site-build.typ renders
// docs/contributing/docs-site-build.md through docs/generate-md.sh (typlite;
// docs/src/lib.typ lists the constraints).
//
#import "../lib.typ": doc-title, just

#metadata((
  output: "docs/contributing/docs-site-build.md",
)) <mindtape-md>

#doc-title[The docs site build]

#just.docs-build() and #just.docs-check() run `tola build`.
`www/templates/site.typ` collects the sources under `www/content/` into one
Typst bundle, with an HTML document per route and a sitemap. The build checks
links, fragments and assets before it replaces `www/public/mindtape/`.
`www/post-build.sh` checks the version on each page before pagefind indexes it.

#just.docs-serve() runs `tola dev` for local edits without the search index.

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
`tola build` checks a site path against its own page list, which holds no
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
