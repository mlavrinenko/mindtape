set quiet := true
set unstable := true
set working-directory := '..'
set script-interpreter := ["bash", "-eo", "pipefail"]

[default]
[private]
list:
    @just --list docs

[doc("Capture live mt output and derive doc facts")]
gen:
    bash www/generate.sh
    bash www/generate-facts.sh

# `--clean`: tola does not track a `json()` read as a page dependency, so an
# incremental build keeps the HTML of a page whose facts changed.

[doc("Build the docs site, its Markdown copies and llms.txt")]
[working-directory("www")]
build: gen
    out=$(tola build --clean 2>&1) || { printf '%s\n' "$out"; exit 1; }
    bash post-build.sh
    pagefind --site public/mindtape --silent
    bash generate-md.sh

[doc("Serve the docs locally with hot reload (no search index)")]
[working-directory("www")]
serve: gen
    tola serve

# Regenerates through mmz, not a `gen` dependency, so the gates that read
# www/generated/ share one run per tree.

[doc("Build, index, and validate the docs site and its Markdown copies")]
[working-directory("www")]
check:
    cd .. && mkdir -p target && flock target/www-generated.lock env MINDTAPE_GENERATED_LOCK=1 mmz just docs::gen
    cd .. && bash .just/scripts/check-schema-urls.sh
    out=$(tola build --clean 2>&1) || { printf '%s\n' "$out"; exit 1; }
    bash post-build.sh
    pagefind --site public/mindtape --silent
    bash generate-md.sh
    cd .. && typst query --root . --target html --features html www/utils/readtime-test.typ '<readtime-ok>' --field value --one >/dev/null
    out=$(tola validate 2>&1) || { printf '%s\n' "$out"; exit 1; }
    cd .. && bash .just/scripts/check-doc-anchors.sh

[doc("Render docs/src Typst sources to repo-root Markdown")]
md:
    bash docs/generate-md.sh

[doc("Fail if generated Markdown has drifted from docs/src")]
[group("gate")]
md-check:
    bash .just/scripts/docs-md-check.sh

[doc("Fail if a visible mt subcommand has no CLI doc entry")]
[group("gate")]
coverage:
    bash .just/scripts/check-doc-coverage.sh

[doc("Fail if a derived crate, DSL field, or sweep flag fact has no doc entry")]
[group("gate")]
facts:
    bash .just/scripts/check-doc-facts.sh

[doc("Fail on a hand-typed just recipe mention outside the generated module")]
[group("gate")]
recipes:
    bash .just/scripts/check-doc-recipes.sh

[doc("Fail on history words, shouting or an em dash in Markdown, comments, schema descriptions and help")]
[group("gate")]
[script]
prose:
    cargo build -p mindtape-cli --tests -q
    ./target/debug/mt _cli --json > target/cli.help
    status=0
    vale --no-global --config=.config/vale-plain.ini --output=line skills/mindtape/references/*.md skills/mindtape/evals/README.md schema/config.schema.json schema/at.schema.json target/cli.help || status=1
    git ls-files -z --cached --others --exclude-standard -- '*.just' '*.yaml' '*.yml' Justfile '*/Justfile' | xargs -0 -r vale --no-global --config=.config/vale-plain.ini --output=line || status=1
    exit $status

[doc("Lint Typst prose with the full Vale style")]
[group("gate")]
vale-prose:
    vale --no-global --config=.config/vale.ini docs/src www/content www/utils $(find www/templates -name '*.typ' ! -name tola.typ)

[doc("Lint task bodies with the full Vale style")]
[group("gate")]
vale-tasks:
    vale --no-global --config=.config/vale.ini truth/tasks

[doc("Fail on a code block typed by hand into a doc source")]
[group("gate")]
blocks:
    bash .just/scripts/check-doc-blocks.sh

# The budget reads the site `check` builds, so it depends on that recipe rather
# than running beside it: two arms building into www/public at once clobber
# each other. The dependency is also what makes the budget an arm of
# `just check` in its own right, so mmz records its pass.

[doc("Fail on a page whose prose runs past its cap")]
[group("gate")]
budget: check
    bash .just/scripts/check-doc-prose-budget.sh

[doc("Fail if a doc code span names an unknown mt command, flag or config key")]
[group("gate")]
spans:
    bash .just/scripts/check-doc-spans.sh

[doc("Lock the docs manifest gate against three known-bad fixtures")]
[group("gate")]
pages-fixture:
    bash .just/scripts/site-pages-fixture-check.sh

# The sources only: a render beside its source would pair every sentence with
# itself.

DOC_PROSE_PATHS := "www/content/*.typ www/content/cli/*.typ www/utils/*.typ docs/src/readme.typ docs/src/agents.typ docs/src/skill.typ skills/mindtape/references/*.md"

[doc("Report near-duplicate prose across the doc sources")]
dup-prose:
    for f in {{ DOC_PROSE_PATHS }}; do jq -n --arg f "$f" --rawfile t "$f" '{file:$f,text:$t}'; done | jq -s -r -f contrib/dup-prose.jq
