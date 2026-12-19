# Each module file repeats these settings, since a module inherits none, and
# adds `working-directory := '..'`, since a module recipe runs in its own file's directory.

set quiet := true
set unstable := true
set script-interpreter := ["bash", "-eo", "pipefail"]

# The docs site, its Markdown renders and the doc gates
[group: "areas"]
mod docs '.just/docs.just'
# Static gates over the source tree
[group: "areas"]
mod lint '.just/lint.just'
# Gates that lock the justfiles, the gate scripts and their fixtures
[group: "areas"]
mod meta '.just/meta.just'
# The CRAP gate over `just cover`'s lcov, and its baseline
[group: "areas"]
mod crap '.just/crap.just'
# Mutation testing sweeps
[group: "areas"]
mod mutants '.just/mutants.just'
# The doc drift lock: check it, re-record it
[group: "areas"]
mod outdatty '.just/outdatty.just'
# The advisory quality signals, and the sweeps that file them
[group: "areas"]
mod advisory '.just/advisory.just'
# The large-backlog benchmark
[group: "areas"]
mod bench '.just/bench.just'
# Install mt, the Typst lib, schema and skill on this machine
[group: "areas"]
mod install '.just/install.just'
# The session start
[group: "areas"]
mod session '.just/session.just'

# The module path is `session orient`, and the short name is what a session types.

alias orient := session::orient

[doc("List available recipes")]
[group("workflow")]
default:
    @just --list

[doc("Run fixes, then run the full check gate")]
[group("workflow")]
fix-check: eject fmt clippy-fix check

[arg('STAGES', pattern='fast|build|cover', help='stages to run (fast, build, cover); all when none')]
[doc("Run every check gate, fast stage first; print only failures and a verdict")]
[group("workflow")]
[no-exit-message]
check *STAGES:
    bash .just/scripts/check.sh {{ STAGES }}

# www/gates.jq reads the gate table, rows in this order, from these stages.

[private]
_check-stages: _check-fast _check-build _check-cover

[parallel]
[private]
_check-fast: (mmz "fmt-check") (mmz "clippy") (mmz "lint::machete") (mmz "lint::workflows") (mmz "lint::shellcheck") (mmz "lint::banners") (mmz "lint::vale-code") (mmz "lint::vale-levels") (mmz "lint::size") (mmz "lint::dry") (mmz "lint::repeats") (mmz "lint::secrets") (mmz "lint::conflict-markers") (mmz "lint::host-details") (mmz "outdatty::check") (mmz "docs::recipes") (mmz "docs::blocks") (mmz "meta::fmt-fixture") (mmz "outdatty::trailer-fixture") (mmz "meta::arg-pattern") (mmz "meta::positional-args") (mmz "meta::script-attr") (mmz "lint::path-attr") (mmz "lint::plural") (mmz "lint::no-just-in-output") (mmz "meta::size-fixture") (mmz "meta::script-scope") (mmz "crap::baseline-check") (mmz "meta::jq-reports") (mmz "meta::gate-drift") (mmz "skill-evals-check") (mmz "skill-drift")

[parallel]
[private]
_check-build: (mmz "test") (mmz "mt-check") (mmz "lint::rustdoc") (mmz "check-examples") (mmz "docs::coverage") (mmz "docs::facts") (mmz "docs::spans") (mmz "docs::prose") (mmz "docs::vale-prose") (mmz "docs::vale-tasks") (mmz "docs::budget") (mmz "docs::md-check") (mmz "docs::pages-fixture") schema-compat

# The private body lives in the lint module, where the other gates sit. This
# wrapper names it through a nested `just`, which is the form `just --dump`
# keeps qualified and `meta::gate-drift` follows to the script's cargo build.
# Private: only `_check-build` runs it, and the script names its own base ref.

[group("gate")]
[private]
schema-compat:
    just lint::schema-compat

[private]
_check-cover: (mmz "cover") (mmz "crap::check")

[doc("Run a just recipe through mmz memoization")]
[group("workflow")]
[no-exit-message]
mmz *ARGS:
    bash .just/scripts/mmz-arm.sh {{ ARGS }}

# worktrunk takes no merge defaults from project config, so they live here.
# `--no-squash` keeps each commit's `Refs:` footer and `--no-commit` refuses a
# dirty tree. Neither recipe cds; the cd directive goes to a throwaway file.

[doc("Fork a sibling worktree on a new branch, with its dev mt built")]
[group("workflow")]
[positional-arguments]
fork slug *args:
    wt switch --create --yes --no-cd "$@"

[doc("Gate, fast-forward the branch onto main and remove its worktree")]
[extension('.sh')]
[group("workflow")]
[positional-arguments]
[script]
land *args:
    cd_file=$(mktemp)
    trap 'rm -f "$cd_file"' EXIT
    WORKTRUNK_DIRECTIVE_CD_FILE="$cd_file" wt merge --no-squash --no-commit --yes "$@"

[doc("Build the project")]
[group("dev")]
[positional-arguments]
build *args:
    cargo build --workspace -q "$@"

# Its own target dir keeps it off the lock `just check` holds on target/, and off target/debug/mt.

[doc("Build the dev shell's mt")]
[group("dev")]
build-mt:
    cargo build -q -p mindtape-cli --bin mt --target-dir target/mt-dev

# nextest runs no doctests; a second `--cargo-quiet` would hide build errors too.

[doc("Run tests only")]
[group("dev")]
[group("gate")]
[positional-arguments]
test *ARGS:
    cargo nextest run --workspace --status-level fail --cargo-quiet "$@"

[doc("Check every task and template against the project's rules")]
[group("dev")]
[group("gate")]
mt-check:
    cargo build -p mindtape-cli --tests -q
    ./target/debug/mt check -q

[doc("Run coverage with cargo-llvm-cov")]
[group("gate")]
cover:
    bash .just/scripts/cover.sh

[doc("Run clippy only")]
[group("dev")]
[group("gate")]
clippy:
    bash .just/scripts/clippy.sh

[doc("Auto-fix clippy warnings")]
[group("dev")]
clippy-fix:
    cargo clippy --fix --workspace --all-targets --allow-dirty --allow-staged -- -D warnings

TOML_FMT_PATHS := ".config/canibump.toml .config/gitleaks.toml .config/mutants.toml .config/nextest.toml .config/release.toml .config/tombi.toml .config/wt.toml .mindtape/actors.toml .mindtape/config.toml Cargo.toml clippy.toml crates/mindtape-cli/Cargo.toml crates/mindtape-cli/src/cmd/init/axes/headers_spec.toml crates/mindtape-cli/src/cmd/init/axes/workflow_flow.toml crates/mindtape-cli/src/cmd/init/axes/workflow_gated.toml crates/mindtape-cli/src/cmd/init/axes/workflow_personal.toml crates/mindtape-cli/src/cmd/init/axes/workflow_todo_done.toml crates/mindtape-cli/src/cmd/init/presets/flow/config.toml crates/mindtape-cli/src/cmd/init/presets/gated/config.toml crates/mindtape-cli/src/cmd/init/presets/personal/config.toml crates/mindtape-cli/src/cmd/init/presets/todo-done/config.toml crates/mindtape/Cargo.toml crates/mindtape/src/at/board.toml crates/mindtape/src/config/defaults.toml crates/mindtape/src/packs/budget.toml crates/mindtape/src/packs/commits.toml crates/mindtape/src/packs/dates.toml crates/mindtape/src/packs/dogfood.toml crates/mindtape/src/packs/eisenhower.toml crates/mindtape/src/packs/flow.toml crates/mindtape/src/packs/ice.toml crates/mindtape/src/packs/links.toml crates/mindtape/src/packs/moscow.toml crates/mindtape/src/packs/rice.toml crates/mindtape/src/packs/tasks.toml crates/mindtape/src/packs/tweaks.toml crates/mindtape/src/packs/wip-caps.toml crates/mindtape/src/packs/wsjf.toml examples/across-projects/.config/mindtape/at.toml examples/across-projects/projects/blog/.mindtape/config.toml examples/across-projects/projects/shop/.mindtape/config.toml examples/api-service/.mindtape/config.toml examples/derived-tags/.mindtape/config.toml examples/docs-shapes/.mindtape/config.toml examples/dsl/.mindtape/config.toml examples/estimates/.mindtape/config.toml examples/goals/.mindtape/config.toml crates/mindtape/benches/fixture/config.toml examples/links/.mindtape/config.toml examples/minimal/.mindtape/config.toml examples/named-sets/.mindtape/config.toml examples/named-sets/actors.toml examples/own-kind/.mindtape/config.toml examples/priority/.mindtape/config.toml examples/records/.mindtape/config.toml examples/recurring/.mindtape/config.toml examples/round-trip/.mindtape/config.toml examples/rules/.mindtape/config.toml examples/self-validating/.mindtape/config.toml examples/statuses/.mindtape/config.toml examples/task-files/.mindtape/config.toml examples/typed-choice/.mindtape/config.toml lib/typst.toml rust-toolchain.toml rustfmt.toml www/tola.toml"
TYPST_FMT_PATHS := "lib truth contrib/golden.typ contrib/practice.typ .mindtape/templates examples/api-service/tasks examples/api-service/.mindtape/templates examples/estimates/.mindtape/templates examples/self-validating/.mindtape/templates examples/named-sets/.mindtape/templates examples/derived-tags/api examples/derived-tags/web examples/goals examples/links/tasks examples/named-sets/tasks examples/own-kind/tasks examples/priority/tasks examples/records/tasks examples/recurring/tasks examples/round-trip/tasks examples/docs-shapes examples/dsl/tasks examples/task-files/tasks examples/typed-choice/tasks examples/typed-choice/.mindtape/templates examples/across-projects/projects/blog/tasks examples/across-projects/projects/shop/tasks examples/lsp examples/rules examples/statuses/tasks www/content www/templates www/utils docs/src"

# A bare `just --fmt` skips every module file.

JUST_FMT_PATHS := ".just/*.just"

[doc("Format code")]
[group("dev")]
fmt:
    cargo fmt --all
    tombi format {{ TOML_FMT_PATHS }}
    typstyle --inplace {{ TYPST_FMT_PATHS }}
    just --fmt
    for f in {{ JUST_FMT_PATHS }}; do just --justfile "$f" --fmt; done

# `just --fmt --check` diffs with the whole file as context; `--dump` does not.

[doc("Check formatting without writing changes (CI-friendly)")]
[group("gate")]
fmt-check:
    cargo fmt --all -- --check
    tombi format --check --quiet {{ TOML_FMT_PATHS }}
    typstyle --check {{ TYPST_FMT_PATHS }}
    just --dump | diff -u Justfile -
    just _fmt-check-just {{ JUST_FMT_PATHS }}

# `just --dump` prints the formatted module, so `diff` fails on drift. A `for`
# keeps only its last body's status, so each failure sets `rc` and the loop
# goes on to list every drifted module.

[private]
_fmt-check-just *FILES:
    rc=0; for f in {{ FILES }}; do just --justfile "$f" --dump | diff -u "$f" - || rc=1; done; exit $rc

[doc("Validate each example project against itself")]
[group("gate")]
check-examples:
    bash .just/scripts/check-examples.sh

[doc("Check every skill eval has a no-docs arm and its fixture exists")]
[group("gate")]
skill-evals-check:
    bash .just/scripts/skill-evals-check.sh

[arg('arm', long='arm', pattern='no-docs|with-skill|both', help='arm to run (no-docs, with-skill, both); both when none')]
[arg('eval', long='eval', pattern='[0-9]*', help='one eval id to run; all six when none')]
[doc("Run the skill evals in a sandbox and grade each trace")]
[group("dev")]
[no-exit-message]
skill-evals arm='both' eval='':
    bash .just/scripts/skill-evals.sh {{ arm }} {{ eval }}

[doc("Fail when an installed skill differs from its source stamp")]
[group("gate")]
skill-drift:
    bash .just/scripts/check-skill-drift.sh

[arg('PCT', pattern='(100|[1-9]?[0-9])', help='linecop baseline percentage (0-100) — files at or above it get ejected')]
[doc("Eject inline tests from Rust files nearing the linecop cap")]
[group("dev")]
eject PCT='90':
    linecop --baseline {{ PCT }} --format paths | ejectest apply . --files-from - --lenient --mod-rs-tests tests

[doc("Cross-check the workspace against Windows (x86_64-pc-windows-gnu)")]
[group("dev")]
check-windows:
    nix develop .#windows --command \
        cargo check --quiet --workspace --all-targets --locked \
        --target x86_64-pc-windows-gnu

# The config is shared by every worktree, so a driver goes only when no
# worktree's .gitattributes names it. `merge.<name>.mindtape` marks the ones
# this recipe registers; an unmarked driver that runs a .just/scripts/ script
# predates the mark. Anything else is the user's and stays.

[doc("Point git at the tracked hooks, register the merge drivers and drop stale ones")]
[extension('.sh')]
[group("dev")]
[script]
install-hooks:
    # git exports GIT_DIR to a hook's children and it beats `git -C`: drop it, so the recipe writes only the repo it runs in.
    unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
    git config core.hooksPath .githooks
    register() {
        git config "merge.$1.name" "$2"
        git config "merge.$1.driver" "$3"
        git config "merge.$1.mindtape" true
    }
    register outdatty ".config/outdatty.lock, merged key by key" 'outdatty merge-lock %O %A %B'
    # jscpd 5.4.3 has no `--merge-baseline`, so the driver merges the three
    # sides key by key: a key only one side changed takes that side, and a key
    # both changed the same way takes it once. A key both changed differently
    # takes ours, which a set of fingerprints cannot reach. The `jscpd` key,
    # the version that minted them, follows the same rule: a side that bumped
    # it takes the merge, and two sides that bumped it differently take ours,
    # because no merge reconciles two fingerprint sets. The gate names the
    # mismatch until someone re-mints.
    register jscpd-baseline ".config/jscpd-baseline.json, merged fingerprint by fingerprint" 'jq -s ".[0] as \$o | .[1] as \$a | .[2] as \$b | (\$o.fingerprints // {}) as \$O | (\$a.fingerprints // {}) as \$A | (\$b.fingerprints // {}) as \$B | (if \$a.jscpd == \$b.jscpd then \$a.jscpd elif \$a.jscpd == \$o.jscpd then \$b.jscpd elif \$b.jscpd == \$o.jscpd then \$a.jscpd else \$a.jscpd end) as \$j | {version: (\$a.version // \$b.version // \$o.version)} + (if \$j then {jscpd: \$j} else {} end) + {fingerprints: (([\$O, \$A, \$B] | map(keys) | add | unique) as \$keys | reduce \$keys[] as \$k ({}; (\$O[\$k]) as \$ov | (\$A[\$k]) as \$av | (\$B[\$k]) as \$bv | (if \$av == \$bv then \$av elif \$av == \$ov then \$bv elif \$bv == \$ov then \$av else \$av end) as \$v | if \$v == null then . else . + {(\$k): \$v} end))}" %O %A %B > %A.tmp && mv %A.tmp %A'
    register crap-baseline ".config/crap-baseline.json, merged entry by entry" 'bash .just/scripts/crap-baseline-merge.sh %O %A %B %P'
    named=$(git worktree list --porcelain | sed -n 's/^worktree //p' | while IFS= read -r tree; do
        sed -n 's/^[^#].*[[:space:]]merge=\([^[:space:]]*\).*/\1/p' "$tree/.gitattributes" 2>/dev/null || true
    done)
    git config --name-only --get-regexp '^merge\..*\.driver$' | sed -e 's/^merge\.//' -e 's/\.driver$//' | while IFS= read -r name; do
        if printf '%s\n' "$named" | grep -qxF -- "$name"; then continue; fi
        if [ "$(git config --get "merge.$name.mindtape")" = true ] || git config --get "merge.$name.driver" | grep -q '\.just/scripts/'; then
            git config --remove-section "merge.$name"
            echo "dropped the stale merge driver $name"
        fi
    done
    rm -f .git/hooks/pre-commit
    echo "installed .githooks and the .config/outdatty.lock, .config/jscpd-baseline.json and .config/crap-baseline.json merge drivers"

# Flakes see only git-known files, so new ones are marked intent-to-add.

[doc("Verify nix build succeeds in a clean sandbox")]
[group("release")]
nix-build:
    git ls-files -z --others --exclude-standard | xargs -0 -r git add --intent-to-add --
    nix build .#default

[doc("Lock, enter and run the flake from a fresh project, as an adopter does")]
[group("release")]
smoke-flake:
    bash .just/scripts/smoke-flake.sh

[arg('DRY_RUN', long='dry-run', value='true', help='run every check, then say what would be pushed')]
[arg('VERSION', pattern='\d+\.\d+\.\d+', help='semver, no leading v (e.g. 0.3.0)')]
[doc("Push main, wait for its CI, then tag and push the tag")]
[group("release")]
[no-exit-message]
release VERSION $DRY_RUN='':
    bash .just/scripts/release.sh {{ VERSION }}
