#!/usr/bin/env bash
# www/generate-reference.sh: capture the mt runs that /filters/,
# /named-sets/, /priority/, /estimates/ and /read-many-projects/ show.
# www/generate.sh calls it with the repo root and the generated/ directory,
# inside the lock it holds, so this script takes no lock of its own.
#
# Read commands run in a fixture in place. Commands that write, or need git,
# run in a copy. Each capture is a record (www/capture.sh). A page prints
# the command from the run. A refusal records the exit code it must return,
# so a refusal that starts passing fails the build.
set -eo pipefail

REPO="$1"
OUT="$2"
if [ -z "$REPO" ] || [ -z "$OUT" ]; then
  echo "usage: generate-reference.sh <repo-root> <generated-dir>" >&2
  exit 1
fi
MT="$REPO/target/debug/mt"
API="$REPO/examples/api-service"
SETS="$REPO/examples/named-sets"

# shellcheck source=www/capture.sh
source "$REPO/www/capture.sh"
# The fixtures' tasks carry dates in the last week of September 2026, so
# "today" is just after them.
export MINDTAPE_NOW=$API_SERVICE_NOW
capture_init

# A commit in a capture copy, with a fixed author and no signing.
COMMIT='git -c user.name=docs -c user.email=docs@example.com -c commit.gpgsign=false commit -q'
pids=()

# the home page proof terminal and /filters/. Each background group owns
# distinct slugs and reads only the fixtures, so the sessions do not depend on
# one another. The groups use the available cores.
(
capture hero-ls "$API" 'mt ls'
capture filters-open "$API" "mt ls 'not terminal'"
capture filters-operators "$API" "mt ls 'x-kind == \"fix\" or (x-kind == \"feat\" and count_paths(derived.changes, \"@source\") <= 2)'"
capture_lines filters-missing "$API" <<'EOF'
mt ls 'estimate.at("src-files", default: 0) > 2'
mt ls 'not (estimate.at("src-files", default: none) != none and estimate.at("src-files", default: none) <= 2)'
EOF
capture filters-starts-with "$API" "mt ls 'lower(title).starts-with(\"fix\")'"
) & pids+=("$!")
(
capture_lines filters-functions "$API" <<'EOF'
mt ls 'estimate.len() > 0 and x-due == none'
mt ls 'lower(title).contains("redis") or lower(id).contains("redis") or lower(body).contains("redis")'  # title, id and body
mt ls 'lower(title).contains("redis")'          # title only
mt ls 'links.any(l => l.kind == "depends-on")'
mt ls 'stale(7) and not terminal'
mt ls '@default and x-kind == "feat"'
EOF
) & pids+=("$!")
(
capture_lines filters-strings "$API" <<'EOF'
mt ls 'lower(title.split().first(default: "").trim(regex("[^\\p{L}\\p{N}]"))) in verbs'
mt ls 'not title.split().first(default: "").trim(regex("[^\\p{L}\\p{N}]")).contains(regex("ing$"))'
mt ls 'lower(title.split().first(default: "").trim(regex("[^\\p{L}\\p{N}]"))) in mindtape-verbs or title.contains(regex("^`"))'
mt ls 'body.contains(regex("(?m)^- TODO:"))'
EOF
capture --exit 2 --expect "unknown variable: verb" filters-unknown-dict "$API" "mt ls 'lower(title.split().first(default: \"\").trim(regex(\"[^\\\\p{L}\\\\p{N}]\"))) in verb'"
capture filters-find "$API" 'mt find login'
capture filters-stale "$API" "mt ls 'stale(7) and not terminal'"
) & pids+=("$!")
(
capture filters-blocked "$API" 'mt ls blocked --columns title,why'
capture_lines filters-graph "$API" <<'EOF'
mt ls ready
mt ls 'tasks.filter(t => t.status != none and t.status.name == "wip").len() > 1 and status != none and status.name == "wip"'
mt ls 'blocks > 0'
mt ls 'topo == 0 and not terminal'
EOF
capture_lines filters-sort "$API" <<'EOF'
mt ls --sort status.date:desc
mt ls --sort topo --sort derived.priority:desc
mt ls --sort blocks:desc -n 1
EOF
) & pids+=("$!")

(
capture_copy P examples/api-service
capture_prep "$P" "git init -q && git add -A && $COMMIT -m fixture"
capture_prep "$P" "mkdir -p src/auth && echo 'fn refresh() {}' >src/auth/session.rs && git add src && $COMMIT -m 'fix(auth): check expires_at on refresh' -m 'Refs: reject-expired-sessions-on-token-refresh'"
capture_lines filters-touches "$P" <<'EOF'
git --no-pager log -1 --format=%B
mt ls 'touches("src/auth/session.rs")'
EOF
) & pids+=("$!")

# /named-sets/
(
capture_lines named-sets-views "$SETS" <<'EOF'
mt ls @waiting
EOF
capture_lines named-sets-dicts "$SETS" <<'EOF'
mt dicts
mt dicts areas
mt dicts actors
EOF
capture --exit 1 --expect 'is not an allowed tag' named-sets-allowed "$SETS" 'mt set fix-the-refund-rounding tags+=payments'
) & pids+=("$!")

# /priority/
(
capture_lines priority-ls "$REPO/examples/priority" <<'EOF'
mt ls --columns title,derived.priority --sort derived.priority:desc
mt ls 'derived.priority >= 7'
EOF
) & pids+=("$!")
(
capture_copy PR examples/priority
capture priority-set "$PR" 'mt set add-rate-limits-to-the-public-api x-priority.impact=4'
) & pids+=("$!")

# /estimates/
# A rule reading changed() needs a git repository. The copy gets one.
(
capture_copy P examples/estimates
capture_prep "$P" "git init -q && git add -A && $COMMIT -m fixture"
capture estimates-eval "$P" 'mt eval rename-the-harvest-cache'
capture estimates-shape-eval "$P" 'mt eval warm-the-cache-on-startup'
capture --exit 1 --expect 'rules\.judgment-stays-small' estimates-cap "$P" 'mt set rename-the-status-glyphs x-difficulty=3'
# shellcheck disable=SC2016 # capture_prep runs this text in the fixture, where $f expands
capture_prep "$P" 'mt wip rewrite-loader && mkdir -p src && for f in a b c d e; do echo x >src/$f.rs; done'
capture estimates-budget "$P" 'mt check'
) & pids+=("$!")

# /read-many-projects/
# The copy is `$HOME` and holds the at.toml under .config/, so `~/projects` is the
# copy's projects/. shop gets a git repository and one linked worktree, the
# fork that the `forks` key keeps out or lets in. The runs start outside every
# project. Each path prints whole, from `~`.
(
    capture_copy P examples/across-projects
    CAPTURE_HOME=$P CAPTURE_CONFIG_HOME=$P/.config
    CAPTURE_PATHS+=("$P=~")
    capture_prep "$P/projects/shop" "git init -q && git add -A && $COMMIT -m fixture && git worktree add -q ../shop-wishlist -b wishlist"
    capture_scratch Q
    capture_lines across-at "$Q" <<'EOF'
mt at
mt at work
EOF
    capture across-board "$Q" 'mt @work'
    capture_lines across-ls "$Q" <<'EOF'
mt @work ls
mt @work ls ready -n 1
mt @work find email
EOF
    capture across-check "$Q" 'mt @work check'
    capture schema-set-ls "$Q" "mt @work ls --json | jq '.projects | map(del(.applied) | .tasks |= map(.id))'"
    capture schema-set-board "$Q" "mt @work board --json | jq '.projects'"
    capture --exit 1 --expect 'runs on one project' across-write "$Q" 'mt @work add fix the coupon field'
    capture_lines across-forks "$Q" <<'EOF'
mt at all
mt at forks
mt @shop-wishlist ls
EOF
) & pids+=("$!")
capture_wait "${pids[@]}"
