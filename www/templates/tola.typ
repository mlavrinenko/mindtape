// Page metadata and wrappers adapted from the Tola 0.7.1 base template.
// Typst renders equations and figures directly for HTML.

// ============================================================================
// Date Utilities
// ============================================================================

/// Parse date string to datetime (strict version).
#let _parse-date(s) = {
  if s == none { return none }
  if type(s) == datetime { return s }
  let s = str(s).split("T").at(0)
  let parts = s.split("-")
  assert(
    parts.len() == 3,
    message: "Invalid date format: '" + s + "', expected YYYY-MM-DD",
  )
  datetime(year: int(parts.at(0)), month: int(parts.at(1)), day: int(
    parts.at(2),
  ))
}

// ============================================================================
// Page Template
// ============================================================================

/// Page template with metadata for Tola SSG.
/// Usage: `tola-page(title: "...", ...)[body]` or `tola-page(title: "...", ..., head: [...])[body]`
///
/// Date fields (date, update) are automatically converted from string to datetime.
#let tola-page(
  // Content metadata (standard fields recognized by Tola SSG)
  title: none,
  summary: none,
  date: none,
  update: none,
  author: none,
  draft: false,
  tags: (),
  permalink: none,
  aliases: (),
  global-header: true,
  // Head content (optional)
  head: [],
  // Body content (required, positional)
  body,
  // Extra metadata fields (order, pinned, etc.)
  ..extra,
) = {
  // Auto-convert date strings to datetime
  let date = _parse-date(date)
  let update = _parse-date(update)

  [#metadata((
    title: title,
    summary: summary,
    date: date,
    update: update,
    author: author,
    draft: draft,
    tags: tags,
    permalink: permalink,
    aliases: aliases,
    global-header: global-header,
    ..extra.named(),
  )) <tola-meta>]

  html.html(lang: "en")[
    #html.head[#head]
    #html.body[#body]
  ]
}

// ============================================================================
// Template Builder
// ============================================================================

/// Create a custom template with automatic parameter forwarding.
///
/// This helper reduces boilerplate when creating templates that extend tola-page.
/// It automatically handles:
/// - Parameter declaration and forwarding to tola-page
/// - Applying base show rules (won't forget `show: base`)
/// - Head content generation from metadata
///
/// Parameters:
/// - `base`: Show rule function to apply (e.g., your custom base with heading styles)
/// - `head`: Function `(meta) => content` to generate <head> content (e.g., og-tags)
/// - `view`: Function `(body, meta) => content` to wrap the body with layout
/// - `transform-meta`: Function `(meta) => meta` to transform metadata before passing to tola-page.
///   Use this to derive fields from source path (e.g., extract date/permalink from filename).
///
/// Example:
/// ```typst
/// #import "/templates/tola.typ": wrap-page
/// #import "/templates/base.typ": base
/// #import "/utils/tola.typ": og-tags
///
/// #let post = wrap-page(
///   base: base,
///   head: (m) => og-tags(title: m.title, published: m.date),
///   view: (body, m) => {
///     show heading.where(level: 1): it => html.h2[#it.body]
///     html.article[
///       #if m.title != none { html.h1[#m.title] }
///       #body
///     ]
///   },
/// )
/// ```
#let wrap-page(
  base: none,
  head: none,
  view: (body, meta) => body,
  transform-meta: none,
) = (body, ..args) => {
  let meta = args.named()

  // Transform meta first (e.g., derive date/permalink from source)
  if transform-meta != none { meta = transform-meta(meta) }

  // Auto-convert date strings to datetime (after transform, so derived dates get converted)
  if "date" in meta { meta.date = _parse-date(meta.date) }
  if "update" in meta { meta.update = _parse-date(meta.update) }

  let head-content = if head != none { head(meta) }
  let base-fn = if base == none { it => it } else { base }

  tola-page(..meta, head: head-content)[
    #show: base-fn
    #view(body, meta)
  ]
}
