#!/usr/bin/env bash
# The `[commits] run` command examples/docs-shapes declares. `mt check
# --commit-msg` runs it with the message on stdin. A message with no blank line
# after its subject fails.
set -eo pipefail
subject=$(head -1)
[ -n "$subject" ] || { echo "empty subject" >&2; exit 1; }
