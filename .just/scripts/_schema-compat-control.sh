#!/usr/bin/env bash
# .just/scripts/_schema-compat-control.sh: the fixtures behind
# `lint::schema-compat` (truth/tasks/gate-a-schema-edit-against-its-major-
# version.typ). Runs from anywhere, given the directory holding the checker.
#
# Each fixture is a throwaway git repository: commit the base, edit the tree,
# run the real checker under a timeout. Cases pin compatible passes and
# structural failures, plus combinators, `additionalProperties`, `$ref`
# siblings, unknown keywords, recursion, the status file and check.sh's green
# and failed verdicts. `SCHEMA_COMPAT_NO_CONTROL` stops recursion;
# `SCHEMA_COMPAT_NO_MT_CHECK` skips the build a synthetic repo has no binary for.
set -eo pipefail
here=$(cd "${1:?usage: _schema-compat-control.sh <scripts-dir>}" && pwd)
checker=$here/schema-compat.sh
# A hook exports GIT_DIR, and a developer's config can sign commits or point
# hooks elsewhere. The fixtures are repositories of their own, so clear both.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
# The gate may run under `just check` or CI. A fixture is its own repository,
# so it starts from HEAD and writes no status into the outer check directory.
unset SCHEMA_COMPAT_BASE SCHEMA_COMPAT_BASE_REF _SCHEMA_COMPAT_CAPTURED MINDTAPE_CHECK_DIR
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_AUTHOR_NAME=schema-compat-control
export GIT_AUTHOR_EMAIL=schema-compat-control@example.test
export GIT_COMMITTER_NAME=schema-compat-control
export GIT_COMMITTER_EMAIL=schema-compat-control@example.test

write_base() {
    cat >schema/output/demo/1.schema.json <<'JSON'
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://example.test/demo/1.schema.json",
  "$defs": {
    "Tag": {"type": "string"},
    "Item": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]},
    "Node": {"type": "object", "properties": {"next": {"$ref": "#/$defs/Node"}, "value": {"type": "string"}}, "required": ["value"]}
  },
  "type": "object",
  "properties": {
    "kind": {"type": "string"}, "count": {"type": ["integer", "null"]},
    "tag": {"$ref": "#/$defs/Tag", "minLength": 2},
    "ext": {"$ref": "https://example.test/a.schema.json"},
    "style": {"anyOf": [{"type": "string"}, {"type": "number"}]}, "state": {"enum": ["a", "b"]},
    "item": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]},
    "ref_tag": {"$ref": "#/$defs/Tag"},
    "list": {"type": "array", "items": {"type": "string"}}, "step": {"type": "integer", "multipleOf": 2},
    "when": {"type": "string", "format": "date"}, "code": {"type": "string", "pattern": "^a"},
    "exam": {"type": "object", "properties": {"x": {"type": "string"}}},
    "root": {"$ref": "#/$defs/Node"}
  },
  "required": ["kind"]
}
JSON
}

edit() {
    local file=$1 filter=$2 out
    out=$(mktemp)
    jq "$filter" "$file" >"$out"
    mv "$out" "$file"
}
mutate_jq() { edit schema/output/demo/1.schema.json "$1"; }
mutate_removed() { mutate_jq 'del(.properties.kind) | .required -= ["kind"]'; }
# shellcheck disable=SC2016 # `$ref` and `$defs` are jq's, not the shell's
mutate_sibling_removed() { mutate_jq '.properties.tag = {"$ref": "#/$defs/Tag"}'; }
# shellcheck disable=SC2016 # `$ref` and `$defs` are jq's, not the shell's
mutate_sibling_moved() { mutate_jq '.properties.tag = {"$ref": "#/$defs/Tag2"} | ."$defs".Tag2 = {"type": "string", "minLength": 2}'; }
mutate_widened_type() { mutate_jq '.properties.step.type = "number"'; }
# shellcheck disable=SC2016 # `$ref` is jq's, not the shell's
mutate_external_ref() { mutate_jq '.properties.ext."$ref" = "https://example.test/b.schema.json"'; }
mutate_ref() {
    # shellcheck disable=SC2016 # `$ref` and `$defs` are jq's, not the shell's
    edit schema/output/demo/1.schema.json \
        '.properties.item = {"$ref": "#/$defs/Item"}'
}
# shellcheck disable=SC2016 # `$defs` is jq's, not the shell's
mutate_recursive_description() { edit schema/output/demo/1.schema.json '."$defs".Node.description = "x"'; }
# shellcheck disable=SC2016 # `$defs` is jq's, not the shell's
mutate_recursive_removal() { edit schema/output/demo/1.schema.json 'del(."$defs".Node.properties.value) | ."$defs".Node.required -= ["value"]'; }
mutate_new_breaking() {
    jq 'del(.properties.kind) | .required -= ["kind"]
        | ."$id" = "https://example.test/demo/2.schema.json"' \
        schema/output/demo/1.schema.json >schema/output/demo/2.schema.json
}
mutate_new_compatible() {
    jq '.properties.note = {"type": "string"}
        | ."$id" = "https://example.test/demo/2.schema.json"' \
        schema/output/demo/1.schema.json >schema/output/demo/2.schema.json
}
mutate_removed_version() { rm schema/output/demo/1.schema.json; }
mutate_changed_with_bump() {
    jq '.properties.note = {"type": "string"}
        | ."$id" = "https://example.test/demo/2.schema.json"' \
        schema/output/demo/1.schema.json >schema/output/demo/2.schema.json
    mutate_jq '.properties.count.type = "integer"'
}

# run_case <name> <pass|fail> <expected message | ''> <mutation command...>
run_case() {
    local name=$1 want=$2 message=$3 repo rc=0 out
    shift 3
    repo=$work/$name
    mkdir -p "$repo/schema/output/demo"
    if ! (
        cd "$repo"
        git init -q
        write_base
        git add -A
        git -c commit.gpgsign=false commit -qm base
        "$@"
        out=$(timeout 30 env SCHEMA_COMPAT_NO_CONTROL=1 SCHEMA_COMPAT_NO_MT_CHECK=1 \
            bash "$checker" 2>&1) || rc=$?
        if [ "$want" = pass ] && [ "$rc" -ne 0 ]; then
            echo "schema-compat-control: $name should pass, exited $rc:" >&2
            echo "$out" >&2
            exit 1
        fi
        if [ "$want" = fail ]; then
            if [ "$rc" -eq 0 ]; then
                echo "schema-compat-control: $name should fail, but passed" >&2
                exit 1
            fi
            if [[ "$out" != *"$message"* ]]; then
                echo "schema-compat-control: $name failed without '$message':" >&2
                echo "$out" >&2
                exit 1
            fi
        fi
    ); then
        return 1
    fi
    printf 'schema-compat-control: %s ok\n' "$name"
}
run_case optional-addition pass '' mutate_jq '.properties.note = {"type": ["string", "null"]}'
# shellcheck disable=SC2016 # the expected message quotes the key literally
run_case removal-without-bump fail 'lost property `kind`' mutate_jq 'del(.properties.kind) | .required -= ["kind"]'
run_case narrowed-type fail 'narrowed type' mutate_jq '.properties.count.type = "integer"'
run_case ref-resolution pass '' mutate_ref
run_case sibling-removed pass '' mutate_sibling_removed
run_case sibling-moved pass '' mutate_sibling_moved
run_case widened-type pass '' mutate_widened_type
run_case external-ref-change fail 'changed a recursive or unresolvable reference' mutate_external_ref
run_case anyOf-added fail 'added a anyOf constraint' mutate_jq '.properties.tag.anyOf = [{"minLength":2}]'
run_case anyOf-reorder pass '' mutate_jq '.properties.style.anyOf |= reverse'
run_case additional-properties-object fail 'restricted additional properties' mutate_jq '.properties.exam.additionalProperties = {"type":"string"}'
run_case additional-properties-false fail 'disallowed additional properties' mutate_jq '.properties.exam.additionalProperties = false'
run_case ref-sibling fail 'added minLength' mutate_jq '.properties.ref_tag.minLength = 2'
run_case pattern-properties fail 'added patternProperties constraint' mutate_jq '.properties.exam.patternProperties = {"^x":{"type":"string"}}'
run_case property-names fail 'added propertyNames constraint' mutate_jq '.properties.exam.propertyNames = {"pattern":"^x"}'
run_case contains fail 'added contains constraint' mutate_jq '.properties.list.contains = {"type":"string","minLength":2}'
run_case prefix-items fail 'added prefixItems constraint' mutate_jq '.properties.list.prefixItems = [{"type":"string"}]'
run_case dependent-schemas fail 'added dependentSchemas constraint' mutate_jq '.dependentSchemas = {"kind":{"required":["count"]}}'
run_case if-then fail 'added if constraint' mutate_jq '.if = {"required":["kind"]} | .then = {"required":["count"]}'
run_case unevaluated-properties fail 'added unevaluatedProperties constraint' mutate_jq '.properties.exam.unevaluatedProperties = false'
run_case future-keyword fail 'added futureKeyword constraint' mutate_jq '.properties.exam.futureKeyword = {"type":"string"}'
run_case items-widened pass '' mutate_jq '.properties.list.items = true'
run_case multiple-of-widened pass '' mutate_jq '.properties.step.multipleOf = 1'
run_case format-changed fail 'a format change needs a version bump' mutate_jq '.properties.when.format = "date-time"'
run_case pattern-changed fail 'a pattern change needs a version bump' mutate_jq '.properties.code.pattern = "^b"'
# shellcheck disable=SC2016 # the expected message quotes the key literally
run_case required-added fail 'added required property `count`' mutate_jq '.required += ["count"]'
run_case enum-added pass '' mutate_jq '.properties.state.enum += ["c"]'
run_case enum-removed fail 'removed enum value "b"' mutate_jq '.properties.state.enum = ["a"]'
run_case description-only pass '' mutate_jq '.description = "x"'
run_case key-reorder pass '' mutate_jq 'to_entries | reverse | from_entries'
run_case recursive-description pass '' mutate_recursive_description
# shellcheck disable=SC2016 # the expected message quotes the key literally
run_case recursive-removal fail 'lost property `value`' mutate_recursive_removal
run_case new-version-breaking pass '' mutate_new_breaking
run_case new-version-compatible fail 'is compatible with demo/1' mutate_new_compatible
run_case removed-version fail 'is missing' mutate_removed_version
run_case changed-with-bump fail 'a version bump leaves demo/1 untouched' mutate_changed_with_bump
# The status file `check.sh` reads: a schema-only failure still writes a fail
# line and a log, without any mmz record.

status_case() {
    local repo=$work/status-repo dir=$work/status-check rc=0
    mkdir -p "$repo/schema/output/demo" "$dir"
    (
        cd "$repo"
        git init -q
        write_base
        git add -A
        git -c commit.gpgsign=false commit -qm base
        mutate_removed
        MINDTAPE_CHECK_DIR=$dir SCHEMA_COMPAT_NO_CONTROL=1 SCHEMA_COMPAT_NO_MT_CHECK=1 \
            timeout 30 bash "$checker" >/dev/null 2>&1 || rc=$?
        [ "$rc" -ne 0 ] || { echo "schema-compat-control: status case passed" >&2; exit 1; }
        IFS=$'\t' read -r outcome how gate log <"$dir/schema-compat.status"
        [ "$outcome" = fail ] && [ "$how" = run ] && [ "$gate" = "just schema-compat" ] \
            || { echo "schema-compat-control: bad status line" >&2; exit 1; }
        # shellcheck disable=SC2016 # the expected message quotes the key literally
        if [ ! -s "$log" ] || ! grep -q 'lost property `kind`' "$log"; then
            echo "schema-compat-control: bad gate log" >&2
            exit 1
        fi
    )
    printf 'schema-compat-control: status-file ok\n'
}
# A type finding names its key path once, not twice.

message_case() {
    local repo=$work/message-repo out
    mkdir -p "$repo/schema/output/demo"
    (
        cd "$repo"
        git init -q
        write_base
        git add -A
        git -c commit.gpgsign=false commit -qm base
        mutate_jq '.properties.count.type = "string"'
        out=$(timeout 30 env SCHEMA_COMPAT_NO_CONTROL=1 SCHEMA_COMPAT_NO_MT_CHECK=1 \
            bash "$checker" 2>&1) || true
        [[ "$out" == *"narrowed type"* ]] \
            || { echo "schema-compat-control: no narrowed-type finding" >&2; exit 1; }
        if [ "$(grep -o ' at ' <<<"$out" | wc -l)" -ne 1 ]; then
            echo "schema-compat-control: finding repeats its path:" >&2
            echo "$out" >&2
            exit 1
        fi
    )
    printf 'schema-compat-control: message ok\n'
}

# The failed-verdict path: check.sh names the arm and prints its log.
verdict_case() {
    local repo=$work/verdict-repo bin=$work/fake-bin run=$work/verdict-run
    mkdir -p "$repo/schema/output/demo" "$bin" "$run"
    (
        cd "$repo"
        git init -q
        write_base
        git add -A
        git -c commit.gpgsign=false commit -qm base
        mutate_removed
    )
    cat >"$bin/just" <<'SH'
#!/usr/bin/env bash
set -eu
if [ "${1:-}" = "--dump" ]; then
    printf '%s\n' '{"recipes":{"_check-stages":{"dependencies":[{"recipe":"_check-fast"},{"recipe":"_check-build"},{"recipe":"_check-cover"}]},"_check-fast":{"dependencies":[]},"_check-build":{"dependencies":[{"recipe":"schema-compat"}]},"_check-cover":{"dependencies":[]}}}'
    exit 0
fi
case "${1:-}" in
    _check-fast | _check-cover) exit 0 ;;
    _check-build)
        cd "$SCHEMA_COMPAT_REPO"
        SCHEMA_COMPAT_NO_CONTROL=1 SCHEMA_COMPAT_NO_MT_CHECK=1 bash "$SCHEMA_COMPAT_CHECKER"
        ;;
    *) exit 0 ;;
esac
SH
    chmod +x "$bin/just"
    (
        cd "$run"
        PATH=$bin:$PATH SCHEMA_COMPAT_REPO=$repo SCHEMA_COMPAT_CHECKER=$checker \
            timeout 60 bash "$here/check.sh" >out 2>&1 || true
        grep -q '==> just schema-compat failed' out \
            || { echo "schema-compat-control: verdict lacks the failed line" >&2; cat out >&2; exit 1; }
        grep -q 'check: 1 of 1 gates failed: just schema-compat' out \
            || { echo "schema-compat-control: verdict lacks the gate name" >&2; cat out >&2; exit 1; }
        # shellcheck disable=SC2016 # the expected message quotes the key literally
        grep -q 'lost property `kind`' out \
            || { echo "schema-compat-control: verdict lacks the gate log" >&2; cat out >&2; exit 1; }
    )
    printf 'schema-compat-control: verdict ok\n'
}
# The green path counts the uncached arm in the pass line.

green_case() {
    local repo=$work/green-repo bin=$work/green-bin run=$work/green-run
    mkdir -p "$repo/schema/output/demo" "$bin" "$run"
    (
        cd "$repo"
        git init -q
        write_base
        git add -A
        git -c commit.gpgsign=false commit -qm base
    )
    cp "$work/fake-bin/just" "$bin/just"
    (
        cd "$run"
        PATH=$bin:$PATH SCHEMA_COMPAT_REPO=$repo SCHEMA_COMPAT_CHECKER=$checker \
            timeout 60 bash "$here/check.sh" >out 2>&1 || true
        grep -q 'check: 1 gates passed (1 run, 0 cached)' out \
            || { echo "schema-compat-control: green verdict misses the arm" >&2; cat out >&2; exit 1; }
        if grep -q '==>' out; then
            echo "schema-compat-control: green verdict reports a failure" >&2
            cat out >&2
            exit 1
        fi
    )
    printf 'schema-compat-control: green ok\n'
}
status_case
message_case
verdict_case
green_case
echo "schema-compat-control: 40 fixtures passed"