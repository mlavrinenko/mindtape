#!/usr/bin/env bash
# www/generate-facts-tables.sh: the three facts behind the pages' tables that
# restate a Rust constant or a pack literal.
#
# www/generate-facts.sh calls this at its end, inside the lock it already
# holds. The three live here because that script is at its line cap, and
# because they share one job: a name the code owns, sliced off `mt _cli
# --json` for a page to render. Each block below argues its fact.
set -eo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT="$SCRIPT_DIR/generated"

# The flock re-exec guard and the atomic emit() helper, shared with the other
# www/generated/ writers (see www/facts-lib.sh).
source "$SCRIPT_DIR/facts-lib.sh"

# hook-env.json
# The `MINDTAPE_*` variables a hook's `run` command sees, off `HOOK_ENV` in
# crates/mindtape-cli/src/cmd/hook_env.rs, which the three call sites read.
# /hooks/ renders the table and doesn't hold a name by hand.
jq '{hook_env: .hook_env}' "$OUT/cli.json" | emit hook-env.json

# pack-tags.json
# Every tag a built-in pack's `when` or `assert` reads through `has_tag`, with
# the pack that reads it. The extractor is `pack_tags()` in
# crates/mindtape/src/config/pack_registry.rs. /require-a-task-shape/ renders
# the names and www/utils/pack-tag-notes.typ the meanings.
jq '{pack_tags: .pack_tags}' "$OUT/cli.json" | emit pack-tags.json

# reserved-components.json
# The path components no task source may sit under, off `RESERVED_COMPONENTS`
# in crates/mindtape/src/task_source.rs, which the loader compares against.
# /concepts/ renders the row.
jq '{reserved_components: .reserved_components}' "$OUT/cli.json" \
  | emit reserved-components.json
