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

# Rename the date field to catch a renderer that only colors x-due.
dates=$(mktemp -d)
trap 'rm -rf "$dates"' EXIT
for variant in builtin local renamed; do
    root="$dates/$variant"
    mkdir -p "$root/.mindtape" "$root/tasks"
    field=x-due
    pack=mindtape:dates
    if [ "$variant" != builtin ]; then
        pack=./dates.toml
        if [ "$variant" = renamed ]; then field=x-deadline; fi
        cat > "$root/dates.toml" <<EOF
[tasks.fields.$field]
type = "date"
display = [{ when = "value < datetime.today() and not terminal", color = "red" }]
[ls.columns.$field]
when = "not column.empty"
EOF
    fi
    printf 'extends = ["%s"]\n[tasks]\nroots = ["tasks"]\n' "$pack" > "$root/.mindtape/config.toml"
    for year in 2000 2100; do
        printf '#import "@local/mindtape:0.5.0": *\n#show: task.with(title: "Review %s", %s: datetime(year: %s, month: 1, day: 1))\n' \
            "$year" "$field" "$year" > "$root/tasks/review-$year.typ"
    done
    MINDTAPE_DATA_HOME='' ./target/debug/mt -w "$root" ls "$field < datetime.today()" \
        --columns "title,$field" --color always > "$root/list"
    grep -q 'Review 2000' "$root/list"
    if grep -q 'Review 2100' "$root/list"; then exit 1; fi
    grep -oE $'\033\\[[0-9;]*31m2000-01-01' "$root/list" > "$root/cell"
done
diff -u "$dates/builtin/list" "$dates/local/list"
diff -u "$dates/builtin/cell" "$dates/renamed/cell"
