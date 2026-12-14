set quiet := true
set unstable := true
set working-directory := '..'
set script-interpreter := ["bash", "-eo", "pipefail"]

[default]
[private]
list:
    @just --list crap

# The old `evalexpr` walk leaves at `delete-evalexpr`. The Typst query takes
# its production callers, so these files score on tests alone until then.

CRAP_EXCLUDES := "--exclude **/main.rs --exclude **/ls/interactive/tui.rs --exclude **/*_tests.rs --exclude **/tests.rs --exclude **/*_tests_*.rs --exclude **/tests_*.rs --exclude **/filter/compare.rs --exclude **/filter/eval.rs --exclude **/filter/predicates.rs --exclude **/filter/prefix.rs --exclude **/filter/strings.rs"

[doc("Gate complex, undertested functions via the CRAP metric")]
[group("gate")]
check:
    bash .just/scripts/crap.sh all {{ CRAP_EXCLUDES }}

[arg('PRUNE', long='prune', value='--prune', help='drop entries whose file the git index no longer holds, without a coverage run')]
[doc("Re-mint .config/crap-baseline.json after a new function or complexity rise; --prune drops entries for deleted files")]
baseline $PRUNE='':
    bash .just/scripts/crap-baseline.sh {{ CRAP_EXCLUDES }} {{ PRUNE }}

[doc("Fail if the CRAP baseline is empty or carries machine-local paths")]
[group("gate")]
baseline-check:
    bash .just/scripts/crap-baseline-check.sh
