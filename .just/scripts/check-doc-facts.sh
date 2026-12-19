#!/usr/bin/env bash
# .just/scripts/check-doc-facts.sh: the body of the `docs::facts` recipe, extracted under
# `truth/tasks/extract-the-long-gate-recipe-bodies-into-scripts.typ`. Every path below is
# repo-root-relative, because the recipe that invokes it runs at the repo root.
#
# Doc-facts gate: the same set-difference idiom as check-doc-coverage.sh, over the facts
# that www/generate-facts.sh and www/generate-site-pages.sh derive. The facts replace a
# hand-maintained list. truth/tasks/derive-the-drift-prone-doc-facts-from-their-sources.typ
# and truth/tasks/derive-site-pages-json-from-the-pages-page-meta-blocks.typ back this
# gate. Most arms pair a generated fact with the Typst dictionary that gives it meaning,
# as crate-map.json does with crate-notes.typ. The rest follow the same shape, from
# dsl-fields to set-commands. The table checks live in .just/scripts/_doc-facts-tables.sh.
# Two arms read the skill's filter reference instead, which an agent reads with no site
# access. Every filter function and every filter field opens a code span there. One arm
# compares the record fields with canonical-field-notes.typ. One checks that every
# argument with a completion references a value source. The pages arms compare the
# manifest with filenames and `NAV`. A page whose declared route disagrees with its
# filename fails. A page with no `NAV` entry is invisible in the sidebar. A `NAV` entry
# with no page leads to a 404. Like check-doc-coverage.sh, the dictionary arms evaluate
# the notes to read their keys rather than grep for quoted strings.
#
# It regenerates its own inputs through `mmz just docs::gen` rather than trusting whatever
# www/generated/ already holds. That runs www/generate.sh, which ends by calling
# generate-facts.sh and then generate-site-pages.sh itself. This gate never depends on
# another recipe having run first. Deriving site-pages.json is a full page compile that
# needs generate.sh's own captures (hero-source.typ, cli.json, …). Calling
# generate-facts.sh directly cannot work. See that script's header. Inside `just check`
# the regenerate is a cache hit for every gate but the first. Whichever docs gate takes
# target/www-generated.lock first runs the generator, and mmz finds the record fresh for
# the rest.
set -eo pipefail
# Hold the www/generated/ lock across generation and all reads below. Some Typst
# imports read that directory at module scope, and docs::check can replace it while
# generating inputs. Both www/generate.sh and docs/generate-md.sh take the lock with the
# same MINDTAPE_GENERATED_LOCK handshake. That handshake is the reason www/generate.sh's
# own lock acquisition below is conditional rather than unconditional. Without it,
# generate.sh trying to take a second lock on the file this fd already holds would
# deadlock against this process.
mkdir -p target
exec 9>target/www-generated.lock
flock 9
export MINDTAPE_GENERATED_LOCK=1
mmz just docs::gen

note_keys() {
    local notes=$1
    typst eval --root . "{ import \"/www/utils/$notes.typ\": $notes; $notes.keys() }" | jq -r '.[]'
}

crates=$(jq -r '.workspace[].name, .substrate[].name' www/generated/crate-map.json)
documented_crates=$(note_keys crate-notes)
missing_crates=$(comm -23 <(sort <<<"$crates") <(sort <<<"$documented_crates"))
if [ -n "$missing_crates" ]; then
    echo "check-doc-facts: undocumented crates (no www/utils/crate-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_crates"
    exit 1
fi

fields=$(jq -r '.fields[].name' www/generated/dsl-fields.json)
documented_fields=$(note_keys dsl-field-notes)
missing_fields=$(comm -23 <(sort <<<"$fields") <(sort <<<"$documented_fields"))
if [ -n "$missing_fields" ]; then
    echo "check-doc-facts: undocumented DSL fields (no www/utils/dsl-field-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_fields"
    exit 1
fi

flags=$(jq -r '.flags[].long' www/generated/sweep-flags.json)
documented_flags=$(note_keys sweep-flag-notes)
missing_flags=$(comm -23 <(sort <<<"$flags") <(sort <<<"$documented_flags"))
if [ -n "$missing_flags" ]; then
    echo "check-doc-facts: undocumented sweep flags (no www/utils/sweep-flag-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_flags"
    exit 1
fi

# The filter-functions arm checks every predicate and function in the filter vocabulary
# (crates/mindtape/src/filter/vocabulary.rs, read back through filter-functions.json). Each one
# opens a code span in the skill's reference, which an agent reads with no site access.
# Each one also has a note in www/utils/filter-function-notes.typ, which /filters/ renders.
# A span opens with the name followed by a non-name character, so `status_date` does not
# document `status`.
fns=$(jq -r '.functions[].name' www/generated/filter-functions.json)
missing_fns=$(while IFS= read -r name; do
    grep -qE "\`$name([^A-Za-z0-9_-]|\$)" skills/mindtape/references/filters.md ||
        echo "$name"
done <<<"$fns")
if [ -n "$missing_fns" ]; then
    echo "check-doc-facts: filter functions missing from skills/mindtape/references/filters.md:" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_fns"
    exit 1
fi
documented_fns=$(note_keys filter-function-notes)
missing_fns=$(comm -23 <(sort <<<"$fns") <(sort <<<"$documented_fns"))
if [ -n "$missing_fns" ]; then
    echo "check-doc-facts: filter functions with no www/utils/filter-function-notes.typ entry:" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_fns"
    exit 1
fi

# The filter-fields arm checks every field in the filter field registry (`FIELDS` in
# crates/mindtape/src/model/fields.rs, read back through filter-fields.json). Each must
# open a code span in the skill's filter reference, which an agent reads with no site
# access. The site's table renders from the same fact, and its build fails on a field
# with no www/utils/filter-field-notes.typ entry. A field name holds dots, so they're
# escaped before the name becomes a pattern.
filter_fields=$(jq -r '.fields[].name' www/generated/filter-fields.json)
page=skills/mindtape/references/filters.md
missing_filter_fields=$(while IFS= read -r name; do
    grep -qE "\`${name//./\\.}([^A-Za-z0-9_.-]|\$)" "$page" || echo "$name"
done <<<"$filter_fields")
if [ -n "$missing_filter_fields" ]; then
    echo "check-doc-facts: filter fields missing from $page:" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_filter_fields"
    exit 1
fi
# The canonical-fields arm checks every field of the `mt ls --json` task record
# (`CanonicalTask`, read back through canonical-fields.json). Each needs a
# www/utils/canonical-field-notes.typ entry, and a note for a field the record
# dropped fails too, so /schema/'s table cannot drift from the type.
record_fields=$(jq -r '.[].name' www/generated/canonical-fields.json)
documented_fields=$(note_keys canonical-field-notes)
missing_fields=$(comm -23 <(sort <<<"$record_fields") <(sort <<<"$documented_fields"))
extra_fields=$(comm -13 <(sort <<<"$record_fields") <(sort <<<"$documented_fields"))
if [ -n "$missing_fields$extra_fields" ]; then
    echo "check-doc-facts: the record fields and canonical-field-notes.typ disagree:" >&2
    while IFS= read -r name; do echo "  - $name has no note" >&2; done <<<"$missing_fields"
    while IFS= read -r name; do echo "  - $name is not a record field" >&2; done <<<"$extra_fields"
    exit 1
fi

# The slot-kinds arm checks every kind in the `slotKind` registry (read back through
# slot-kinds.json). Each needs a www/utils/slot-kind-notes.typ entry. The templates page
# never renders a kind without its note.
kinds=$(jq -r '.kinds[].name' www/generated/slot-kinds.json)
documented_kinds=$(note_keys slot-kind-notes)
missing_kinds=$(comm -23 <(sort <<<"$kinds") <(sort <<<"$documented_kinds"))
if [ -n "$missing_kinds" ]; then
    echo "check-doc-facts: undocumented slot kinds (no www/utils/slot-kind-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_kinds"
    exit 1
fi

# The link-kinds arm checks every built-in kind (`BUILTIN_KINDS`, read back through
# link-kinds.json). Each needs a www/utils/link-kind-notes.typ entry. The links page
# never renders a kind without its note.
link_kinds=$(jq -r '.kinds[].name' www/generated/link-kinds.json)
documented_link_kinds=$(note_keys link-kind-notes)
missing_link_kinds=$(comm -23 <(sort <<<"$link_kinds") <(sort <<<"$documented_link_kinds"))
if [ -n "$missing_link_kinds" ]; then
    echo "check-doc-facts: undocumented link kinds (no www/utils/link-kind-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_link_kinds"
    exit 1
fi

bash .just/scripts/_doc-facts-tables.sh

# The set-commands arm checks every command the registry marks `runs_on_set` (read back
# through set-commands.json). Each needs a www/utils/set-command-notes.typ entry, so no
# page lists a set command without saying what it does there.
set_commands=$(jq -r '.commands[]' www/generated/set-commands.json)
documented_set_commands=$(note_keys set-command-notes)
missing_set_commands=$(comm -23 <(sort <<<"$set_commands") <(sort <<<"$documented_set_commands"))
if [ -n "$missing_set_commands" ]; then
    echo "check-doc-facts: undocumented set commands (no www/utils/set-command-notes.typ entry):" >&2
    while IFS= read -r name; do echo "  - $name" >&2; done <<<"$missing_set_commands"
    exit 1
fi

# The completions arm checks that every value-taking argument clap declares names where
# its values come from (truth/tasks/emit-shell-completions-from-the-binary-that-answers-
# them.typ). Both sides come out of cli.json, which is `mt _cli --json`. The "declared"
# side is the live parser, and the "sourced" side is
# crates/mindtape-cli/src/cli/completion/mod.rs's `SOURCES` table reflected back through
# it. Reading the table through the binary rather than grepping the file makes the two
# sides comparable. A mention the parser never sees cannot satisfy this, and an argument
# renamed in one place fails instead of quietly passing.
#
# Two exclusions, neither a skip list. A `flag` takes no value, so there is nothing to
# complete. An argument with `possible_values` is a ValueEnum, which clap completes from
# the parser itself. Naming those in `SOURCES` would restate a list the parser already
# owns, the committed-script mistake this whole feature exists to avoid.
#
# `Source::None` counts as sourced: it is a recorded decision carrying its reason
# (cli.json shows it as a null source with a non-null reason). The unit test in
# cli/completion/tests.rs holds those reasons non-empty. The third state, an argument the
# table does not name at all, fails the check. A new completable argument looks exactly
# like this on the commit that adds it.
# shellcheck disable=SC2016 # a jq program, whose $names are jq's
completable='[ (.globals[] | .path = "") ]
  + [ .commands[] | .name as $c | (.args[] | .path = $c) ]
  + [ .commands[] | .name as $c | .subcommands[] | .name as $s
      | (.args[] | .path = "\($c) \($s)") ]
  | .[] | select(.kind != "flag") | select(.possible_values == null)'
declared_args=$(jq -r "$completable"' | "\(.path) \(.id)"' www/generated/cli.json)
sourced_args=$(jq -r "$completable"' | select(.completion != null) | "\(.path) \(.id)"' \
    www/generated/cli.json)
missing_args=$(comm -23 <(sort <<<"$declared_args") <(sort <<<"$sourced_args"))
if [ -n "$missing_args" ]; then
    echo "check-doc-facts: arguments with no completion value source" \
        "(no crates/mindtape-cli/src/cli/completion/mod.rs SOURCES entry):" >&2
    while IFS= read -r name; do echo "  - mt $name" >&2; done <<<"$missing_args"
    exit 1
fi

# The pages arm, part one: filename vs. the route each page declares.
# www/generate-site-pages.sh builds site-pages.json from each page's own `<page-meta>`
# block, keyed by the route that block declares, not by the filename. So this diff is
# "file vs. the page's own claim about its route". Comparing that against the filename
# catches a `<page-meta>` route pointed at another page's route.
# www/generate-site-pages.sh already refuses two pages declaring the same route. This
# catches one declaring the wrong one, which is a valid route that simply is not this
# file's. The route a file maps to is tola's own layout rule, applied here rather than
# read from anywhere. Under that rule, index.typ serves "/" and every other <path>.typ
# under www/content/ serves "/<path>/". The whole point is to catch the file and its own
# declared route disagreeing.
routes=$(jq -r '.pages | keys_unsorted[]' www/generated/site-pages.json)
page_routes=$(shopt -s globstar; for f in www/content/**/*.typ; do
    stem=${f#www/content/}
    stem=${stem%.typ}
    if [ "$stem" = "index" ]; then echo "/"; else echo "/$stem/"; fi
done)
unlisted=$(comm -23 <(sort <<<"$page_routes") <(sort <<<"$routes"))
if [ -n "$unlisted" ]; then
    echo "check-doc-facts: content pages whose declared route matches no filename-derived route:" >&2
    while IFS= read -r route; do echo "  - $route" >&2; done <<<"$unlisted"
    exit 1
fi
orphaned=$(comm -13 <(sort <<<"$page_routes") <(sort <<<"$routes"))
if [ -n "$orphaned" ]; then
    echo "check-doc-facts: filename-derived routes with no page declaring them:" >&2
    while IFS= read -r route; do echo "  - $route" >&2; done <<<"$orphaned"
    exit 1
fi

# The pages arm, part two: the manifest vs. www/utils/site.typ's `NAV`, the other place
# a person writes a route by hand. The manifest doesn't feed `NAV` any more (`NAV` only
# carries group titles and reading order). The two can disagree. A page missing from
# `NAV` is invisible in the sidebar. A `NAV` entry for a route that doesn't exist 404s
# the moment it's clicked. Evaluate `NAV` to collect the routes. The set difference
# itself is .just/scripts/_nav-diff.sh, which
# truth/tasks/pin-the-docs-manifest-gate-failures-with-a-selftest.typ extracted. That
# lets site-pages-fixture-check.sh pin it against a synthetic pair of route lists
# without paying for this regenerate.
nav_routes=$(typst eval --root . '{ import "/www/utils/site.typ": NAV; NAV.map(g => g.items).flatten() }' \
    | jq -r '.[]')
# A nested page, such as /cli/ls/, opens from its parent page and shares its parent's
# sidebar entry, so `NAV` lists top-level routes only. Its parent has to be a `NAV`
# route, or nothing in the sidebar leads to it.
top_routes=$(grep -E '^/([^/]+/)?$' <<<"$routes")
strays=$(grep -vE '^/([^/]+/)?$' <<<"$routes" | while IFS= read -r route; do
    parent=$(sed -E 's|[^/]+/$||' <<<"$route")
    grep -qxF "$parent" <<<"$nav_routes" || echo "$route"
done)
if [ -n "$strays" ]; then
    echo "check-doc-facts: nested pages whose parent route is not in www/utils/site.typ's NAV:" >&2
    while IFS= read -r route; do echo "  - $route" >&2; done <<<"$strays"
    exit 1
fi
bash .just/scripts/_nav-diff.sh "$top_routes" "$nav_routes"
