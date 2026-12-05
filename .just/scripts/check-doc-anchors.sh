#!/usr/bin/env bash
# .just/scripts/check-doc-anchors.sh: the body of `just docs::check`'s last arm.
# Runs from the repo root, after `tola build`, and reads the built site.
#
# A `#fragment` link that points at a missing id lands at the top of the target
# page and says nothing. The route exists. The manifest gate passes, and the
# reader sees a page rather than a 404. Two such links sat in the tree until
# this arm found them, both pointing at a heading label the renderer dropped.
#
# A heading's id is its label when it carries one, and a slug of its text
# otherwise (www/templates/base.typ). The layout writes ids of its own, and the
# skip link points at one. The arm reads the ids the built HTML emits rather
# than re-deriving the rule. A change to the rule leaves this script alone.
#
# The arm checks an internal link only. An external URL's fragment belongs to
# another site, and a relative link stays outside the routes this build owns.
set -eo pipefail

SITE=www/public/mindtape

[ -d "$SITE" ] || {
    echo "check-doc-anchors: $SITE is missing; run \`just docs build\` first" >&2
    exit 1
}

# The file a route renders to. `/` is the site root, and every other route is a
# directory holding an index.html.
page_for() { # <route>
    if [ "$1" = "/" ]; then
        printf '%s/index.html' "$SITE"
    else
        printf '%s%s/index.html' "$SITE" "$1"
    fi
}

broken=$(
    while IFS= read -r f; do
        route=${f#"$SITE"}
        route=${route%/index.html}
        [ -n "$route" ] || route=/
        grep -o 'href="[^"]*#[^"]*"' "$f" | sed 's/^href="//; s/"$//' |
            while IFS= read -r href; do
                case "$href" in
                    http://* | https://* | mailto:*) continue ;;
                esac
                target=${href%%#*}
                frag=${href#*#}
                [ -n "$frag" ] || continue
                [ -n "$target" ] || target=$route
                target=${target#/mindtape}
                target=${target%/}
                [ -n "$target" ] || target=/
                page=$(page_for "$target")
                if [ ! -f "$page" ]; then
                    printf '%s\t%s\tno page\n' "$route" "$href"
                elif ! grep -qF "id=\"$frag\"" "$page"; then
                    printf '%s\t%s\tno id\n' "$route" "$href"
                fi
            done
    done < <(find "$SITE" -name index.html | sort)
)

if [ -n "$broken" ]; then
    echo "check-doc-anchors: a fragment link names no id on its target page:" >&2
    printf '%s\n' "$broken" | sort -u |
        while IFS=$'\t' read -r route href why; do
            printf '  %-30s %-44s %s\n' "$route" "$href" "$why" >&2
        done
    echo "check-doc-anchors: label the heading, or point the link at an id the page emits" >&2
    exit 1
fi
