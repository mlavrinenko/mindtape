#!/usr/bin/env bash
# .just/scripts/check-doc-blocks.sh: the body of `just docs::blocks`. Runs from the repo root.
#
# A code block typed by hand into a doc source shows text that nothing runs or
# validates, so it drifts from what mt accepts and the reader cannot tell. A
# block in www/content, www/utils or docs/src comes from a checked fixture, a
# capture read from www/generated/, or a derived fact. A checked fixture is a
# `docs:slice` that www/generate-examples.sh cuts from examples/. This gate
# fails, naming file and line, on a block typed straight into the source
# instead. _doc-blocks-lib.sh defines what counts as written in the source.
#
# There is no marker and no list. A block that is not a slice, a capture or a
# fact fails, because a block typed into the source is the one thing no gate
# downstream can keep true.
#
# The control (_doc-blocks-control.sh) runs first: a scanner with nothing to read would
# report a clean tree.
set -eo pipefail

# shellcheck source=.just/scripts/_doc-blocks-lib.sh
source .just/scripts/_doc-blocks-lib.sh

bash .just/scripts/_doc-blocks-control.sh

shopt -s globstar nullglob
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
# www/utils/readtime-test.typ is the counter's own fixture: it must hold a
# block of each shape, so it is the one source the scan skips.
utils=()
for f in www/utils/*.typ; do
    [ "$f" = www/utils/readtime-test.typ ] || utils+=("$f")
done
doc_blocks_scan docs/src/**/*.typ www/content/**/*.typ "${utils[@]}" >"$tmp"
doc_blocks_judge "$tmp"
