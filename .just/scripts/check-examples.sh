#!/usr/bin/env bash
# Body of `just check-examples`: each fixture another tool runs `mt` against,
# checked against its own project. Each fixture's `[[typst.local-packages]]`
# points `@local/mindtape` at this checkout's lib/. An empty
# MINDTAPE_DATA_HOME removes the machine-global package. A fixture that lost
# its entry reads the prelude `mt` embeds, which a test keeps equal to lib/,
# and never another checkout's. XDG_DATA_HOME would not do: `dirs` reads it on
# Unix only.
#
# One `--tests` build, then the binary itself: a plain `cargo run` relinks
# target/debug/mt without the features the test arm links it with.
set -eo pipefail
examples=(
    minimal links estimates dsl statuses rules goals api-service derived-tags
    round-trip named-sets own-kind priority recurring task-files typed-choice records
    docs-shapes across-projects/projects/shop across-projects/projects/blog
)
cargo build -p mindtape-cli --tests -q
for ex in "${examples[@]}"; do
    MINDTAPE_DATA_HOME='' ./target/debug/mt -w "examples/$ex" check -q
done

# examples/own-kind exists to prove its own field reaches every reader, so a
# fixture that loses one fails here. `mt check` loads the declaration and the
# commit rule but does not parse a view until a listing reads it, and the
# undeclared-x refusal is not in this binary yet.
MINDTAPE_DATA_HOME='' ./target/debug/mt -w examples/own-kind config show --json |
    jq -e '
      .config.tasks.fields["x-kind"].required == "not terminal"
      and .config.tasks.naming.stem == "{x-kind}-{slug}"
      and .config.views.features.filter == "not terminal and x-kind == \"feature\""
      and any(.config.commits.rules[]; .name == "feature-commits-carry-work" and .scope == "task")
    ' >/dev/null
MINDTAPE_DATA_HOME='' ./target/debug/mt -w examples/own-kind ls @features --json |
    jq -e '[.tasks[] | select(.extras["x-kind"] == "feature")] | length == 1' >/dev/null
