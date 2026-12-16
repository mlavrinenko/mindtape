#!/usr/bin/env bash
# With a task, test its proposed transcript on a copy. Without one, check the
# current examples. Never give a command from a task to a shell.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/truth/golden"
if [ "${1:-}" = --staged ]; then
    # Compare the complete staged set, not just paths mentioned by the patch.
    git diff --quiet -- truth/golden || { echo "stage all golden edits" >&2; exit 1; }
    git archive HEAD truth/golden | tar -x -C "$work"
    git diff --cached --name-only -z -- truth/tasks > "$work/paths"
    mapfile -d '' -t paths < "$work/paths"
    if [ "${#paths[@]}" != 1 ]; then
        echo "promote one approved example with its closing task" >&2
        exit 1
    fi
    git show ":${paths[0]}" > "$work/task.typ"
    git show "HEAD:${paths[0]}" > "$work/approved.typ"
    grep -Eq '^  x-kind: "ux-change",$' "$work/approved.typ"
    grep -Eq '^  status: (accepted|wip)\(' "$work/approved.typ"
    grep -Eq '^  status: done\(' "$work/task.typ"
    set -- "$work/approved.typ" staged
else
    cp truth/golden/*.txt "$work/truth/golden/"
fi

if [ "$#" -gt 0 ]; then
    # Reject mode changes, renames, git metadata and paths outside this copy.
    awk '
        /^== / { section = ($0 == "== TO-BE") }
        section && /^```diff$/ { reading = 1; count++; next }
        reading && /^```$/ { reading = 0; closed++; next }
        reading { print }
        END { if (count != 1 || closed != 1) exit 1 }
    ' "$1" > "$work/change.diff" || { echo "expected one fenced diff under TO-BE" >&2; exit 1; }
    awk '
        /^--- / { if ($0 !~ /^--- (a\/truth\/golden\/[a-z0-9-]+\.txt|\/dev\/null)$/) exit 1; next }
        /^\+\+\+ / { if ($0 !~ /^\+\+\+ b\/truth\/golden\/[a-z0-9-]+\.txt$/) exit 1; next }
        /^@@ / || /^[ +\-]/ || /^$/ { next }
        { exit 1 }
    ' "$work/change.diff" || { echo "only text patches under truth/golden/ are allowed" >&2; exit 1; }
    unset GIT_DIR GIT_INDEX_FILE GIT_WORK_TREE GIT_PREFIX
    git -C "$work" apply --check change.diff
    git -C "$work" apply change.diff
    if [ "${2:-}" = staged ]; then
        diff -ur "$work/truth/golden" truth/golden
    elif diff -qr truth/golden "$work/truth/golden" >/dev/null; then
        echo "the patch does not change an example" >&2
        exit 1
    fi
fi

for expected in "$work"/truth/golden/*.txt; do
    IFS= read -r line < "$expected"
    read -r -a words <<< "$line"
    # Limit transcripts to read-only commands in checked fixtures.
    if [[ ! $line =~ ^\$\ mt\ -w\ examples/[a-z0-9-]+\ (ls|templates)(\ |$) ]]; then
        echo "unsupported transcript: $line" >&2
        exit 1
    fi
    for arg in "${words[@]:5}"; do
        case "$arg" in --columns|--sort|--json|--limit|--reverse|--format|[a-zA-Z0-9]*) ;;
            *) echo "unsupported argument: $arg" >&2; exit 1 ;;
        esac
    done
    printf '%s\n' "$line" > "$work/actual"
    MINDTAPE_DATA_HOME='' "${MT:-mt}" "${words[@]:2}" >> "$work/actual"
    diff -u "$expected" "$work/actual"
done
