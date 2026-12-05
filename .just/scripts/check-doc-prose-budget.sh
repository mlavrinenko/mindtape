#!/usr/bin/env bash
# .just/scripts/check-doc-prose-budget.sh: the body of `just docs::budget`.
# Runs from the repo root, after `tola build`, and reads the built site.
#
# A page's prose is what a reader reads. The walk in www/utils/readtime.typ
# counts text, headings, lists and links, and skips code blocks, tables,
# figures and anything marked `skim`. The layout writes that count onto the
# read-time badge, so this gate measures exactly what the badge shows.
#
# The cap depends on the page's job, because a reference page earns more prose
# than a command page does:
#
#   - a CLI command page: 600 words. A command has flags, and a table lists
#     them. Prose above the table is the part that rots.
#   - a recipe: 800 words. A reader arrives with a problem and leaves with a
#     config block.
#   - everything else: 1200 words. A reference page may run longer, and past
#     this it is two pages wearing one title.
#
# A page over its cap fails. The fix is to cut, to move a fact to the page that
# owns it, or to split the page in two. Raising the cap is not one of them.
set -eo pipefail

SITE=www/public/mindtape
PAGES=www/generated/site-pages.json

[ -d "$SITE" ] || {
    echo "check-doc-prose-budget: $SITE is missing; run \`just docs build\` first" >&2
    exit 1
}
[ -f "$PAGES" ] || {
    echo "check-doc-prose-budget: $PAGES is missing; run \`just docs::gen\` first" >&2
    exit 1
}

# The recipe routes, from the sidebar's own group. A page that moves out of
# Recipes takes the reference cap with it, which is the point: the cap follows
# the reader's job, not the file's path.
recipes=$(jq -r '.groups[] | select(.title == "Recipes") | .routes[]' "$PAGES")

cap_for() { # <route>
    local route=$1 r
    case "$route" in
        /cli/*) echo 600; return ;;
    esac
    while IFS= read -r r; do
        [ "$r" = "$route" ] && { echo 800; return; }
    done <<<"$recipes"
    echo 1200
}

fail=0
rows=$(
    while IFS= read -r f; do
        route=${f#"$SITE"}
        route=${route%/index.html}
        [ -n "$route" ] || route=/
        route="$route/"
        prose=$(grep -o 'data-readtime-prose="[0-9]*"' "$f" | head -1 | grep -o '[0-9]*' || true)
        [ -n "$prose" ] || continue
        cap=$(cap_for "$route")
        if [ "$prose" -gt "$cap" ]; then
            printf '%s\t%s\t%s\n' "$prose" "$cap" "$route"
        fi
    done < <(find "$SITE" -name index.html | sort)
)

if [ -n "$rows" ]; then
    echo "check-doc-prose-budget: a page over its prose cap:" >&2
    printf '%s\n' "$rows" | sort -rn |
        while IFS=$'\t' read -r prose cap route; do
            printf '  %-28s %5s words, cap %s\n' "$route" "$prose" "$cap" >&2
        done
    echo "check-doc-prose-budget: cut the page, move a fact to the page that owns it, or split it" >&2
    fail=1
fi

exit $fail
