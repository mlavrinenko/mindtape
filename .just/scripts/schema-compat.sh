#!/usr/bin/env bash
# .just/scripts/schema-compat.sh: the body of the private `lint::schema-compat`
# gate (truth/tasks/gate-a-schema-edit-against-its-major-version.typ). Runs
# from the repo root, like the recipe that invokes it.
#
# A recorded schema's version marks a breaking change. An edit that keeps every
# old instance valid stays in the current file. An edit that removes a
# property, narrows a type or tightens any other constraint adds a new version
# file. It leaves the old one untouched, and an old `$schema` URL still
# resolves to the shape it named.
#
# The base is a git ref, which mmz cannot hash. The recipe runs directly from
# `_check-build`, with no `mmz` wrapper and no cache record. The local default
# is `HEAD`. A check then sees exactly what a commit would land. CI passes a
# pull request's merge base in `SCHEMA_COMPAT_BASE`. It passes a push's range
# start, or the pushed commit when neither exists. Any other base goes in the
# first argument or in that variable.
#
# The gate compares each output with the same path at the base ref. A file
# present at the base and in the tree may change compatibly in place. A file
# that only the tree has is a new version. It must be newer than every base
# version and must break something. A compatible edit belongs in the old file.
# No version bump removes a file. A file that only the base has fails.
#
# `.just/scripts/schema-compat.jq` owns the structural comparison. It resolves
# `$ref` through `$defs` with a visited set, applies structural siblings beside
# a reference, and reads every non-annotation keyword. Moving a definition
# between an inline position and a reference is then not a change, and an
# unknown constraint is never invisible. `./target/debug/mt schema --check`
# runs first. A stale generated schema then fails with `mt`'s own message
# before this gate reads it.
#
# The control fixtures run first because a checker that stopped reading a shape
# would otherwise report every edit compatible. `_schema-compat-control.sh`
# builds throwaway repositories and doesn't need a built `mt`.
set -eo pipefail

# Inside `just check`, record this arm the way `.just/scripts/mmz-arm.sh`
# records an mmz arm. check.sh reads every `$MINDTAPE_CHECK_DIR/*.status`, so
# this uncached arm gets the same log, pass count and failed-gate line. The
# log holds the whole run, control fixtures and build included.
if [ -n "${MINDTAPE_CHECK_DIR:-}" ] && [ -z "${_SCHEMA_COMPAT_CAPTURED:-}" ]; then
    dir=$MINDTAPE_CHECK_DIR
    log=$dir/schema-compat.log
    rm -f "$log"
    rc=0
    _SCHEMA_COMPAT_CAPTURED=1 bash "${BASH_SOURCE[0]}" "$@" >"$log" 2>&1 || rc=$?
    outcome=pass
    [ "$rc" -eq 0 ] || outcome=fail
    printf '%s\t%s\t%s\t%s\n' "$outcome" run "just schema-compat" "${log#"$PWD"/}" >"$dir/schema-compat.status"
    exit "$rc"
fi

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)

if [ -z "${SCHEMA_COMPAT_NO_CONTROL:-}" ]; then
    bash "$here/_schema-compat-control.sh" "$here" || exit 1
fi

base=${1:-${SCHEMA_COMPAT_BASE:-HEAD}}
[ -n "$base" ] || base=HEAD
# A push of a new branch sends an all-zero `before`, which is not a commit.
# HEAD is the only base such a branch has.
case $base in
    *[!0]*) ;;
    *) base=HEAD ;;
esac
if ! base=$(git rev-parse --verify --quiet "$base^{commit}"); then
    echo "schema-compat: base ref '$base' is not a commit in this repository" >&2
    exit 1
fi

if [ -z "${SCHEMA_COMPAT_NO_MT_CHECK:-}" ]; then
    cargo build -p mindtape-cli --tests -q
    ./target/debug/mt schema --check
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

base_paths=$(git ls-tree -r --name-only "$base" -- schema/output 2>/dev/null || true)
tree_paths=$(find schema/output -type f -name '*.schema.json' 2>/dev/null | sort || true)

# `schema/output/<name>/<version>.schema.json` -> each part. Only numeric
# versions are schema versions. Anything else is not this gate's file.
schema_path() { printf 'schema/output/%s/%s.schema.json' "$1" "$2"; }

versions() {
    awk -F/ -v name="$1" '
        $1 == "schema" && $2 == "output" && $3 == name && $4 ~ /^[0-9]+\.schema\.json$/ {
            sub(/\.schema\.json$/, "", $4)
            print $4
        }
    ' <<<"$2" | sort -n -u
}

names=$(
    { printf '%s\n' "$base_paths"; printf '%s\n' "$tree_paths"; } |
        awk -F/ '$1 == "schema" && $2 == "output" && $4 ~ /^[0-9]+\.schema\.json$/ { print $3 }' |
        sort -u
)

fail=0
first=1

# report <output> <message>: print one finding, keeping the first gate line.
report() {
    if [ "$first" -eq 1 ]; then
        echo "schema-compat: $1 $2" >&2
        first=0
    else
        echo "  $1 $2" >&2
    fi
    fail=1
}

# detail <result>: the first breaking change, with its key path when its own
# text does not already name the leaf.
detail() {
    local what loc leaf
    what=$(jq -r '.breaking[0].what' <<<"$1")
    loc=$(jq -r '.breaking[0].path | join(".")' <<<"$1")
    leaf=${loc##*.}
    if [ -n "$loc" ] && [[ "$what" != *" at "* ]] && [[ "$what" != *"\`$leaf\`"* ]]; then
        printf '%s at %s' "$what" "$loc"
    else
        printf '%s' "$what"
    fi
}

while IFS= read -r name; do
    [ -n "$name" ] || continue
    base_versions=$(versions "$name" "$base_paths")
    tree_versions=$(versions "$name" "$tree_paths")

    new_versions=$(comm -13 \
        <(printf '%s\n' "$base_versions" | sed '/^$/d' | sort -u) \
        <(printf '%s\n' "$tree_versions" | sed '/^$/d' | sort -u))
    removed_versions=$(comm -23 \
        <(printf '%s\n' "$base_versions" | sed '/^$/d' | sort -u) \
        <(printf '%s\n' "$tree_versions" | sed '/^$/d' | sort -u))
    bumped=0
    [ -z "$new_versions" ] || bumped=1

    while IFS= read -r version; do
        [ -n "$version" ] || continue
        report "$name/$version" "is missing; a version file is never removed"
    done <<<"$removed_versions"

    highest_base=$(printf '%s\n' "$base_versions" | sed '/^$/d' | tail -n 1)

    while IFS= read -r version; do
        [ -n "$version" ] || continue
        path=$(schema_path "$name" "$version")
        [ -f "$path" ] || continue
        git show "$base:$path" >"$tmp/base.json"
        if cmp -s "$tmp/base.json" "$path"; then
            continue
        fi
        if ! result=$(timeout 30 jq -n --slurpfile base "$tmp/base.json" --slurpfile tree "$path" \
            -f "$here/schema-compat.jq" 2>"$tmp/jq.err"); then
            report "$name/$version" "could not be compared: $(cat "$tmp/jq.err")"
            continue
        fi
        if [ "$(jq -r '.breaking | length' <<<"$result")" -gt 0 ]; then
            if [ "$bumped" -eq 1 ]; then
                report "$name/$version" "changed; a version bump leaves $name/$version untouched"
            else
                report "$name/$version" "$(detail "$result"); bump the version and leave $name/$version"
            fi
        elif [ "$bumped" -eq 1 ]; then
            report "$name/$version" "changed; a version bump leaves $name/$version untouched"
        fi
    done <<<"$base_versions"

    while IFS= read -r version; do
        [ -n "$version" ] || continue
        # A new output with no prior file has nothing to break.
        [ -n "$highest_base" ] || continue
        if [ "$version" -le "$highest_base" ]; then
            report "$name/$version" "is not newer than $name/$highest_base; a bump adds a higher version"
            continue
        fi
        git show "$base:$(schema_path "$name" "$highest_base")" >"$tmp/base.json"
        path=$(schema_path "$name" "$version")
        if ! result=$(timeout 30 jq -n --slurpfile base "$tmp/base.json" --slurpfile tree "$path" \
            -f "$here/schema-compat.jq" 2>"$tmp/jq.err"); then
            report "$name/$version" "could not be compared: $(cat "$tmp/jq.err")"
            continue
        fi
        if [ "$(jq -r '.breaking | length' <<<"$result")" -eq 0 ]; then
            report "$name/$version" "is compatible with $name/$highest_base; a version marks a breaking change, so edit $name/$highest_base in place"
        fi
    done <<<"$new_versions"
done <<<"$names"

exit "$fail"
