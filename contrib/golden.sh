#!/usr/bin/env bash
# Run from the project root, as mt hooks and the example gate do.
set -eu
exec python3 contrib/golden.py "$@"
