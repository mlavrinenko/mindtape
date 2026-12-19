#!/usr/bin/env bash
# .just/scripts/_doc-facts-tables.sh: the three `docs::facts` arms that hold a
# page's table to the names the code owns.
#
# `check-doc-facts.sh` calls this after regenerating www/generated/, inside the
# lock it holds. The three live here because that script is at its line cap.
# They also share one shape: a fact's names against the page or notes file
# that renders them, a set difference in both directions. A name the fact
# gains with no row fails, and a row for a name the fact dropped fails too.
#
# The hook-env and reserved-components arms read the page itself, through the
# `<hook-env-name>` and `<reserved-component>` markers each page emits from
# inside the row it renders. The marker travels with the row, so a page that
# stops rendering a name stops emitting its marker. A marker emitted from the
# fact instead would make the arm a tautology: it would compare the fact with
# itself and pass whatever the table showed.
#
# The pack-tags arm reads www/utils/pack-tag-notes.typ, the dictionary that
# gives each tag its meaning. /require-a-task-shape/ asserts the same set at
# build time, so a tag with no note fails the page compile too.
#
# The control runs first, because this gate's failure mode is a false green:
# an arm that doesn't read anything looks the same as an arm that passes. It builds
# synthetic facts and pages under target/ and checks both matching and
# mismatching sets. The arms return 2 for an input error, distinct from a
# mismatch, so a failed read cannot stand in for an empty set.
set -eo pipefail

tmp=$(mktemp -d -p target)
trap 'rm -rf "$tmp"' EXIT

# The set difference in both directions, and the failure message that reports each
# side. `$1` is the label, `$2` the fact's names, `$3` the page's, and the
# last two the words each side's failure ends with.
compare() { # <label> <fact-names> <page-names> <missing> <extra>
    local label=$1 fact=$2 page=$3 missing_msg=$4 extra_msg=$5 missing extra name
    missing=$(comm -23 <(sort <<<"$fact") <(sort <<<"$page"))
    extra=$(comm -13 <(sort <<<"$fact") <(sort <<<"$page"))
    [ -n "$missing$extra" ] || return 0
    echo "check-doc-facts: $label disagree:" >&2
    while IFS= read -r name; do
        [ -z "$name" ] || echo "  - $name $missing_msg" >&2
    done <<<"$missing"
    while IFS= read -r name; do
        [ -z "$name" ] || echo "  - $name $extra_msg" >&2
    done <<<"$extra"
    return 1
}

# The hook-env arm checks every `MINDTAPE_*` variable a hook's `run` command
# sees. The names come from `HOOK_ENV` in
# crates/mindtape-cli/src/cmd/hook_env.rs. The arm reads them back through
# hook-env.json.
# /hooks/ builds its table from the fact and marks each row it renders.
hook_env_arm() { # <root> <page> <fact>
    local root=$1 page=$2 fact=$3 names rows
    names=$(jq -r '.hook_env[].name' "$fact") || return 2
    rows=$(typst eval --root "$root" --in "$page" --target html --features html \
        'query(<hook-env-name>).map(it => it.value)' | jq -r '.[]') || return 2
    compare "the hook environment and $page" "$names" "$rows" \
        "has no row on $page" "is not in HOOK_ENV"
}

# The pack-tags arm checks every tag a pack's `when` or `assert` reads from
# `tags`. The extractor is `pack_tags()` in
# crates/mindtape/src/config/pack_registry.rs. It reads each expression back
# through pack-tags.json. Each tag needs a www/utils/pack-tag-notes.typ entry,
# which says what it means.
pack_tags_arm() { # <notes-import> <fact>
    local notes=$1 fact=$2 names keys
    names=$(jq -r '.pack_tags[].tag' "$fact") || return 2
    keys=$(typst eval --root . --input "notes=$notes" \
        '{ import sys.inputs.notes: pack-tag-notes; pack-tag-notes.keys() }' | jq -r '.[]') || return 2
    compare "pack tags and $notes" "$names" "$keys" \
        "has no note" "is not a pack tag"
}

# The reserved-components arm checks every path component no task source may
# sit under. The names come from `RESERVED_COMPONENTS` in
# crates/mindtape/src/task_source.rs, read back through
# reserved-components.json. /concepts/ builds the row from the fact and marks
# each name it renders.
reserved_components_arm() { # <root> <page> <fact>
    local root=$1 page=$2 fact=$3 names rows
    names=$(jq -r '.reserved_components[]' "$fact") || return 2
    rows=$(typst eval --root "$root" --in "$page" --target html --features html \
        'query(<reserved-component>).map(it => it.value)' | jq -r '.[]') || return 2
    compare "the reserved components and $page" "$names" "$rows" \
        "has no row on $page" "is not in RESERVED_COMPONENTS"
}

# Run one arm and require its exit status. `$1` is the label, `$2` the status
# the arm must return, and the rest the arm and its arguments.
expect() { # <label> <want> <arm> <args>...
    local label=$1 want=$2 rc=0
    shift 2
    "$@" >"$tmp/control.out" 2>&1 || rc=$?
    [ "$rc" -eq "$want" ] && return 0
    echo "check-doc-facts: control failed: $label: exit $rc, want $want" >&2
    sed 's/^/    /' "$tmp/control.out" >&2
    exit 1
}

# The control proves each arm passes on a fact and a page that name the same
# set. It also proves an arm fails on a page that drops a name, and on one
# that adds a name the fact doesn't hold. The pages are the real shape, a marker inside each rendered
# row, so a page that stops rendering a name stops emitting its marker.
control() {
    local d=$tmp/control
    mkdir -p "$d"

    printf '{"hook_env":[{"name":"A","carries":"a"},{"name":"B","carries":"b"}]}\n' \
        >"$d/hook-env.json"
    cat >"$d/hook-ok.typ" <<'EOF'
#let rows = json("hook-env.json").hook_env
#table(columns: 2, ..rows.map(row => ([#metadata(row.name) <hook-env-name>#raw(row.name)], row.carries)).flatten())
EOF
    cat >"$d/hook-missing.typ" <<'EOF'
#let rows = json("hook-env.json").hook_env.slice(0, 1)
#table(columns: 2, ..rows.map(row => ([#metadata(row.name) <hook-env-name>#raw(row.name)], row.carries)).flatten())
EOF
    cat >"$d/hook-extra.typ" <<'EOF'
#let rows = json("hook-env.json").hook_env
#table(columns: 2, ..rows.map(row => ([#metadata(row.name) <hook-env-name>#raw(row.name)], row.carries)).flatten(), [#metadata("C") <hook-env-name>#raw("C")], [c])
EOF
    expect "hook-env, both names" 0 hook_env_arm . "$d/hook-ok.typ" "$d/hook-env.json"
    expect "hook-env, a dropped row" 1 hook_env_arm . "$d/hook-missing.typ" "$d/hook-env.json"
    expect "hook-env, a stray row" 1 hook_env_arm . "$d/hook-extra.typ" "$d/hook-env.json"

    printf '{"reserved_components":[".a",".b"]}\n' >"$d/reserved.json"
    cat >"$d/reserved-ok.typ" <<'EOF'
#let rows = json("reserved.json").reserved_components
#table(columns: 1, [#rows.map(name => [#metadata(name) <reserved-component>#raw(name)]).join(", ")])
EOF
    cat >"$d/reserved-missing.typ" <<'EOF'
#let rows = json("reserved.json").reserved_components.slice(0, 1)
#table(columns: 1, [#rows.map(name => [#metadata(name) <reserved-component>#raw(name)]).join(", ")])
EOF
    cat >"$d/reserved-extra.typ" <<'EOF'
#let rows = json("reserved.json").reserved_components
#table(columns: 1, [#rows.map(name => [#metadata(name) <reserved-component>#raw(name)]).join(", "), #metadata(".c") <reserved-component>#raw(".c")])
EOF
    expect "reserved, both names" 0 reserved_components_arm . "$d/reserved-ok.typ" "$d/reserved.json"
    expect "reserved, a dropped name" 1 reserved_components_arm . "$d/reserved-missing.typ" "$d/reserved.json"
    expect "reserved, a stray name" 1 reserved_components_arm . "$d/reserved-extra.typ" "$d/reserved.json"

    printf '{"pack_tags":[{"tag":"a","pack":"p"},{"tag":"b","pack":"p"}]}\n' >"$d/pack-tags.json"
    printf '#let pack-tag-notes = ("a": [A], "b": [B])\n' >"$d/notes-ok.typ"
    printf '#let pack-tag-notes = ("a": [A])\n' >"$d/notes-missing.typ"
    printf '#let pack-tag-notes = ("a": [A], "b": [B], "c": [C])\n' >"$d/notes-extra.typ"
    expect "pack tags, both names" 0 pack_tags_arm "/$d/notes-ok.typ" "$d/pack-tags.json"
    expect "pack tags, a dropped note" 1 pack_tags_arm "/$d/notes-missing.typ" "$d/pack-tags.json"
    expect "pack tags, a stray note" 1 pack_tags_arm "/$d/notes-extra.typ" "$d/pack-tags.json"

    printf '{"pack_tags":[]}\n' >"$d/pack-tags-empty.json"
    printf '#let pack-tag-notes = (:)\n' >"$d/notes-empty.typ"
    expect "pack tags, both empty" 0 pack_tags_arm "/$d/notes-empty.typ" "$d/pack-tags-empty.json"
    expect "pack tags, misspelled import with an empty fact" 2 \
        pack_tags_arm "/$d/notes-typo.typ" "$d/pack-tags-empty.json"
}

control
hook_env_arm www www/content/hooks.typ www/generated/hook-env.json
pack_tags_arm /www/utils/pack-tag-notes.typ www/generated/pack-tags.json
reserved_components_arm www www/content/concepts.typ www/generated/reserved-components.json
