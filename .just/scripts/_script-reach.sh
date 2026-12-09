#!/usr/bin/env bash
# .just/scripts/_script-reach.sh: the code lines everything a recipe reaches
# would run, for a caller that judges the lines itself. check-gate-drift.sh
# reads them for a cargo build. Same walk as _script-graph.sh
# (_script-graph-lib.sh), so both scripts learn the same shell forms. Unlike
# it, recipe dependencies are edges here, so `check` lands on every arm it
# hands to `mmz`, and on a module recipe's own `gen`.
#
# Usage: _script-reach.sh [`--also` glob]... [`--recipes`] <just-dump.json>
# <recipe>..., from a tree root holding `.just/scripts/*.sh`. `--also` adds
# scripts outside that directory as nodes (www/*.sh). Prints `where<TAB>line`
# for each recipe body line and each non-comment, non-heredoc script line the
# recipes reach, a recipe named `<recipe> body line N` and a script `path:N`.
# `--recipes` prints the names of the recipes the walk reaches instead, one
# per line, for a caller that judges the arm set rather than the code.
set -eo pipefail

extra=()
recipes_only=0
while :; do
    case ${1:-} in
    --also)
        extra+=("${2:?--also needs a glob}")
        shift 2
        ;;
    --recipes)
        recipes_only=1
        shift
        ;;
    *) break ;;
    esac
done
if [ $# -lt 2 ]; then
    echo "script-reach: usage: _script-reach.sh [--also GLOB]... [--recipes] <just-dump.json> <recipe>..." >&2
    exit 1
fi
dump=$1
shift
reach=1

here=$(dirname "${BASH_SOURCE[0]}")
# shellcheck source=.just/scripts/_script-graph-lib.sh
source "$here/_script-graph-lib.sh"

declare -A seen=()
queue=()
for recipe in "$@"; do
    if ! grep -qxF "$recipe" <<<"$recipes"; then
        echo "script-reach: $recipe names no recipe in the dump" >&2
        exit 1
    fi
    seen["r:$recipe"]=1
    queue+=("r:$recipe")
done
while [ ${#queue[@]} -gt 0 ]; do
    node=${queue[0]}
    queue=("${queue[@]:1}")
    while IFS= read -r next; do
        [ -n "$next" ] || continue
        [ -z "${seen[$next]}" ] || continue
        seen["$next"]=1
        queue+=("$next")
    done <<<"${adjacent[$node]}"
done

if [ "$recipes_only" -eq 1 ]; then
    printf '%s\n' "${!seen[@]}" | sed -n 's/^r://p' | sort
    exit 0
fi

awk -F'\t' 'NR == FNR { keep[$0] = 1; next } $1 in keep { print $2 "\t" $3 }' \
    <(printf '%s\n' "${!seen[@]}") <(printf '%s\n' "$lines")
