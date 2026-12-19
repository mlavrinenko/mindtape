#!/usr/bin/env bash
# www/generate-guides.sh: capture the mt runs that /templates/, /agents/ and
# /derived-tags/ show, against examples/api-service/ and
# examples/derived-tags/, and copy the flake /quickstart/ quotes. www/generate.sh calls it inside the lock it holds,
# so this script takes no lock of its own. It is a separate file to keep
# generate.sh under the 300-line Shell cap.
#
# The terminal transcripts are records (www/capture.sh). The capture checks
# each refusal's exit code and reason, and the page prints the command it ran.
# The JSON and Typst outputs the pages quote as code are plain files that
# `run` writes.
set -eo pipefail

REPO="$1"
OUT="$2"
MT="$REPO/target/debug/mt"
API="$REPO/examples/api-service"
TAGS="$REPO/examples/derived-tags"

# shellcheck source=www/capture.sh
source "$REPO/www/capture.sh"
# The api-service tasks carry dates in the last week of September 2026, so
# "today" is just after them.
export MINDTAPE_NOW=$API_SERVICE_NOW
capture_init

# run <file> <project> <mt args...>: write one run's stdout to `OUT`/<file>,
# from the project's own directory. Every path mt prints is relative. It
# reads the capture area's data home and allows the project's commands there,
# as a capture does, so no approval of the builder's changes a run.
run() {
  local file="$1" dir="$2"
  shift 2
  (
    cd "$dir" && export MINDTAPE_DATA_HOME="$CAPTURE_DATA_HOME"
    "$MT" allow >/dev/null && "$MT" --color never "$@"
  ) >"$OUT/$file"
}

# /quickstart/: the flake a Nix project takes `mt` from, as `just smoke-flake`
# locks and runs it, without the header that names that recipe.
sed '1,/^{/{/^#/d}' "$REPO/examples/nix-adopter/flake.nix" >"$OUT/nix-adopter-flake.nix"

# /templates/: the template, the slots mt finds in it, and the task that one
# values file fills. `--print` checks the task and prints it without writing
# it. The run leaves the fixture untouched.
cp "$API/.mindtape/templates/task.typ" "$OUT/api-service-template.typ"
capture api-service-describe "$API" 'mt add --describe'
cat >"$OUT/api-service-values.yaml" <<'YAML'
title: Log slow database queries
as-is: |
  The monthly report takes 9 seconds, and the log does not say which query was slow.

  + Run `curl localhost:8080/reports/monthly`.
  + 🔴 It takes 9 seconds, and the log does not say which query was slow.
to-be: |
  - 🟢 A query slower than 500 ms logs its SQL and duration at `warn`.
changes: |
  - `src/db.rs`: time each query and log the slow ones.
  - `src/config.rs`: read the threshold from `SLOW_QUERY_MS`.
out-of-scope: |
  - Tracing every query.
YAML
run api-service-add-print.typ "$API" add -f "$OUT/api-service-values.yaml" --print

# /agents/: a listing cut to one task, and an add that doesn't name slot values.
# Stdin is not a terminal, so mt doesn't open an editor and refuses instead.
run api-service-ls-ready.json "$API" ls ready -n 1 --json
capture --exit 2 --expect 'missing required slot' api-service-add-refused "$API" 'mt add "Log slow database queries" --print </dev/null'

# /templates/: the refusal that names another template, and `mt check` on a
# template whose literal is not an allowed value. Each is a scratch
# project the capture writes.
capture_scratch T
mkdir -p "$T/.mindtape/templates"
cat >"$T/.mindtape/config.toml" <<'TOML'
[tasks]
roots = ["tasks"]

[tasks.fields.x-kind]
type = { type = "string", enum = ["feat", "dev"] }
required = true

[tasks.fields.x-difficulty]
type = "integer"

[[tasks.rules]]
name = "dev-sets-difficulty"
when = 'x-kind == "dev"'
assert = 'x-kind != "dev" or x-difficulty == 3'
message = "a dev chore carries x-difficulty 3"
severity = "error"
TOML
cat >"$T/.mindtape/templates/task.typ" <<'TYP'
#import "@local/mindtape:0.3.0": *
#show: task.with(
  title: slot("title"),
  x-kind: slot("x-kind"),
)
TYP
cat >"$T/.mindtape/templates/dev.typ" <<'TYP'
#import "@local/mindtape:0.3.0": *
#show: task.with(
  title: slot("title"),
  x-kind: "dev",
  x-difficulty: 3,
)
TYP
capture --exit 1 --expect 'rules\.dev-sets-difficulty.*hint: .*sets that field itself: mt add -t dev' \
  add-template-hint "$T" 'mt add --template task --name t --set title=T --set x-kind=dev'
capture_prep "$T" 'test ! -e tasks/t.typ'
capture --expect 'x-difficulty: 3' add-template-hint "$T" \
  'mt add -t dev --name t --set title=T --print'

capture_scratch B
mkdir -p "$B/.mindtape/templates"
cat >"$B/.mindtape/config.toml" <<'TOML'
[tasks]
roots = ["tasks"]

[tasks.fields.x-kind]
type = { type = "string", enum = ["fix"] }
TOML
for name in bug task; do
  cat >"$B/.mindtape/templates/$name.typ" <<'TYP'
#import "@local/mindtape:0.3.0": *
#show: task.with(
  title: slot("title", example: "Fix the crash on save"),
  x-kind: "bug",
)
TYP
done
capture --exit 1 --expect 'is not an allowed value' check-template-stale "$B" 'mt check'

# /templates/: even a lone task.typ needs `--template` or a configured default.
# With an explicit template, the text slot escapes the code span and warns.
capture_scratch S
mkdir -p "$S/.mindtape/templates"
printf '[tasks]\nroots = ["tasks"]\n' >"$S/.mindtape/config.toml"
cat >"$S/.mindtape/templates/task.typ" <<'TYP'
#import "@local/mindtape:0.3.0": *
#show: task.with(title: slot("title"))

#slot("summary", kind: "text", example: "Lint before you push")
TYP
capture --expect '^task +2 slots$' template-no-default "$S" 'mt templates'
capture --exit 2 --expect 'no default template configured.*hint: run mt templates, then pass --template or set \[templates\] default' \
  template-no-default "$S" "mt add Speed up CI --set 'summary=Lint before you push'"
capture_prep "$S" 'test ! -e tasks/speed-up-ci.typ'
capture --expect 'warning: escaped the markup in a text slot.*summary' add-text-slot-span "$S" \
  "mt add --template task Speed up CI --set 'summary=Run \`make lint\` first'"

# /derived-tags/: every task with the tags mt derives for it, and a filter on
# one derived tag.
run derived-tags-ls.json "$TAGS" ls '' --json
capture derived-tags-ls-auth "$TAGS" "mt ls '\"auth\" in tags'"
