#!/usr/bin/env bash
# www/generate-import-export.sh: run the /import-export/ recipes and record
# them. www/generate.sh calls it inside the lock it holds, so this script takes
# no lock of its own.
#
# The imports run the contrib/jq adapters over their test inputs, in a project
# `mt init --no-input` made. The round trip exports examples/round-trip/ with
# `mt ls '' --json`, imports the file into a new project and lists it there.
# The export recipes run against the same fixture.
#
# `mt import` exits 1 when it skips a record. A skip fails the build, and the
# round trip fails it when the new project's tasks differ from the ones
# exported.
set -eo pipefail

REPO="$1"
OUT="$2"
MT="$REPO/target/debug/mt"
JQ="$REPO/contrib/jq/import"

# shellcheck source=www/capture.sh
source "$REPO/www/capture.sh"
# The fixture's dates are in late September 2026, so "today" is just after.
export MINDTAPE_NOW=$API_SERVICE_NOW
capture_init

# `capture_one` <slug> <dir>: capture all stdin as one command. A quoted
# heredoc keeps a multi-line command exactly as the reader sees it.
capture_one() { capture "$1" "$2" "$(cat)"; }

# imports from other trackers
capture_scratch P
capture_prep "$P" 'mt init --no-input'
# The jq adapters carry each tracker's own keys as `x-` extras, and the due
# date as `x-due`. Declare them, or `mt import` refuses every record that
# carries one. Each adapter carries a tracker-shaped object, and the
# declaration stays open.
capture_prep "$P" 'printf "[tasks.fields.x-tw]\ntype = { type = \"object\", additionalProperties = true }\n\n[tasks.fields.x-gh]\ntype = { type = \"object\", additionalProperties = true }\n\n[tasks.fields.x-todotxt]\ntype = { type = \"object\", additionalProperties = true }\n\n[tasks.fields.x-due]\ntype = \"date\"\n" >> .mindtape/config.toml'
mkdir -p "$P/contrib/jq/import"
cp "$JQ"/*.jq "$P/contrib/jq/import/"
cp "$JQ/fixtures/taskwarrior.in.json" "$P/taskwarrior.json"
cp "$JQ/fixtures/github.in.json" "$P/issues.json"
jq -r '.[]' "$JQ/fixtures/todo.txt.in.json" >"$P/todo.txt"

capture import-taskwarrior "$P" 'jq -f contrib/jq/import/taskwarrior.jq taskwarrior.json | mt import'
capture import-github "$P" 'jq -f contrib/jq/import/github.jq issues.json | mt import --dir tasks/github'
capture_one import-todotxt "$P" <<'EOF'
jq -R -s 'split("\n") | map(select(length > 0))' todo.txt \
  | jq -f contrib/jq/import/todo.txt.jq | mt import
EOF

# the round trip
capture_copy SRC examples/round-trip
NEW="$(dirname "$SRC")/new-project"
mkdir "$NEW"
capture_lines round-trip-export "$SRC" <<'EOF'
mt ls ''
mt ls '' --json > tasks.json
EOF
capture_lines round-trip-import "$NEW" <<'EOF'
mt init --no-input --priority ice
printf '[tasks.fields.x-ops]\ntype = { type = "object", additionalProperties = true }\n\n[tasks.fields.x-assignee]\ntype = "string"\n\n[tasks.fields.x-due]\ntype = "date"\n' >> .mindtape/config.toml
mt import ../round-trip/tasks.json
mt ls ''
EOF
capture_prep "$NEW" "diff <(jq -S '.tasks | sort_by(.id)' ../round-trip/tasks.json) <(mt ls '' --json | jq -S '.tasks | sort_by(.id)')"

# exports to other formats
capture_one export-todotxt "$SRC" <<'EOF'
mt ls '' --json | jq -r '.tasks[] | select(.status.name != "cancelled")
  | .derived.priority as $p
  | [ (if .status.name == "done" then "x" else empty end),
      (if ($p | type) == "number" and $p >= 7 then "(A)" else empty end),
      .title,
      (.tags[] | "+" + .),
      (.extras["x-due"] // empty | "due:" + .) ]
  | join(" ")'
EOF
capture export-csv "$SRC" "mt ls '' --format csv"
capture_one export-csv-jq "$SRC" <<'EOF'
mt ls '' --json | jq -r '["title", "status", "priority", "due"],
  (.tasks[] | [.title, .status.name, .derived.priority, .extras["x-due"]])
  | @csv'
EOF
capture_one export-taskwarrior "$SRC" <<'EOF'
mt ls '' --json | jq '[.tasks[] | {
    description: .title,
    status: ({done: "completed", cancelled: "deleted"}[.status.name] // "pending"),
    tags: .tags,
    due: (if .extras["x-due"] then (.extras["x-due"] | gsub("-"; "")) + "T000000Z" else null end)
  } | with_entries(select(.value != null))]'
EOF

# /schema/
# The output index, one full record, the record a collector scores and the
# number it derives, all from examples/dsl/, which declares the ICE record. The
# envelope comes with its records counted. www/generate.sh pins
# MINDTAPE_SCHEMA_BASE empty. The index lists the canonical URL a released
# binary prints.
capture schema-list "$SRC" 'mt schema'
capture schema-record "$SRC" "mt ls 'id == \"expire-idle-sessions\"' --json | jq '.tasks[0]'"
capture schema-priority "$REPO/examples/dsl" "mt ls '' --json | jq -c '.tasks[] | {id, derived, extras}'"
capture schema-envelope "$SRC" "mt ls -n 1 --json | jq '.tasks |= length'"
