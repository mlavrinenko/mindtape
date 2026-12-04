#!/usr/bin/env bash
# .just/scripts/dry-reasons.sh: the reasons sidecar check for `lint::dry` and
# `lint::dry-baseline`. Runs from the repo root, like the recipes that invoke
# it.
#
# The dry gate tolerates every clone whose fingerprint is in
# .config/jscpd-baseline.json. The gate lets a tolerated clone through, so the
# baseline alone does not distinguish a coincidence from a clone nobody got
# to. This check makes .config/jscpd-baseline-reasons.json the audit trail: every
# fingerprint in the baseline needs a non-empty reason, and every reason needs
# a fingerprint in the baseline. A re-mint that adds a fingerprint without a
# reason fails here, so a new clone cannot enter the baseline silently. A fix
# that drops a fingerprint leaves its reason behind, and the second half fails
# until the reason goes too.
#
# The reasons file is a flat JSON object, fingerprint to sentence, sorted by
# fingerprint. The sentence states the clone's shape and says why no helper
# removes it, or why the match is a coincidence. The house style is
# .config/jscpd-repeats-reasons.json.
#
# With a fresh baseline and its json report as arguments, the check also
# compares the two. A fingerprint that only the committed file holds is stale.
# A clone the report marks new is absent from it. The gate passes both paths
# from a copy of the baseline that jscpd `--update-baseline` rewrote, so one
# scan answers both questions. A stale fingerprint's repair is
# `just lint dry-baseline`, which rewrites the baseline and drops the reasons
# of the fingerprints it does not hold. The no-argument form, which
# `dry-baseline` runs after that repair, checks the reasons alone.
#
# A missing baseline or reasons file fails with the command or the file that
# fixes it.
set -eo pipefail

BASELINE=.config/jscpd-baseline.json
REASONS=.config/jscpd-baseline-reasons.json
FRESH=${1:-}
REPORT=${2:-}

if [ -n "$FRESH" ] && [ -z "$REPORT" ]; then
    echo "dry: a fresh baseline needs the jscpd report beside it" >&2
    exit 1
fi
if [ -n "$REPORT" ] && [ ! -f "$REPORT" ]; then
    echo "dry: $REPORT is missing; jscpd wrote no json report" >&2
    exit 1
fi

if [ ! -f "$BASELINE" ]; then
    echo "dry: $BASELINE is missing; run \`just lint dry-baseline\`" >&2
    exit 1
fi
if [ ! -f "$REASONS" ]; then
    echo "dry: $REASONS is missing; add one reason per tolerated clone" >&2
    exit 1
fi

# A reason is a non-empty string. A null, a number or an empty sentence is not
# a reason, and the gate refuses the file rather than counting the key.
if ! jq -e 'type == "object" and all(.[]; type == "string" and length > 0)' "$REASONS" >/dev/null 2>&1; then
    echo "dry: $REASONS must be an object of non-empty reason strings" >&2
    exit 1
fi

status=0

new_filter='.duplicates[] | select(.isNew)
    | "  crates/\(.firstFile.name):\(.firstFile.start)-\(.firstFile.end) ~ "
    + "crates/\(.secondFile.name):\(.secondFile.start)-\(.secondFile.end)"'

# The comparison runs both directions. Each direction needs a control. A
# fixture holds one fingerprint both sides keep, one that only the committed
# file holds and one that only the fresh file holds. A clone report marks one
# new copy and one known one. A comparator that ignores its input fails these
# checks.
if [ -n "$FRESH" ]; then
    old='{"fingerprints":{"aaaaaaaaaaaaaaaa":1,"bbbbbbbbbbbbbbbb":1}}'
    fresh='{"fingerprints":{"bbbbbbbbbbbbbbbb":1,"cccccccccccccccc":1}}'
    control_stale=$(comm -23 \
        <(jq -r '.fingerprints | keys[]' <<<"$old" | sort) \
        <(jq -r '.fingerprints | keys[]' <<<"$fresh" | sort))
    control_report='{"duplicates":[
        {"isNew":true,"firstFile":{"name":"a.rs","start":1,"end":2},
         "secondFile":{"name":"b.rs","start":3,"end":4}},
        {"isNew":false,"firstFile":{"name":"c.rs","start":5,"end":6},
         "secondFile":{"name":"d.rs","start":7,"end":8}}
    ]}'
    control_new=$(jq -r "$new_filter" <<<"$control_report")
    if [ "$control_stale" != "aaaaaaaaaaaaaaaa" ]; then
        echo "dry: the stale-fingerprint diff cannot separate a dropped key from a kept one" >&2
        echo "  it reported: ${control_stale:-nothing} — fix the diff, not the fixture" >&2
        exit 1
    fi
    if [ "$control_new" != "  crates/a.rs:1-2 ~ crates/b.rs:3-4" ]; then
        echo "dry: the new-clone filter cannot separate a new copy from a known one" >&2
        echo "  it reported: ${control_new:-nothing} — fix the filter, not the fixture" >&2
        exit 1
    fi
fi

# A fingerprint that the fresh run does not produce is dead metadata. A
# clone cannot fail against it, and its reason explains a window the tree
# lost. The one-command repair rewrites the baseline and drops the reasons
# with it.
if [ -n "$FRESH" ]; then
    stale=$(comm -23 \
        <(jq -r '.fingerprints | keys[]' "$BASELINE" | sort) \
        <(jq -r '.fingerprints | keys[]' "$FRESH" | sort))
    if [ -n "$stale" ]; then
        count=$(printf '%s\n' "$stale" | wc -l)
        if [ "$count" -eq 1 ]; then
            echo "dry: 1 fingerprint in $BASELINE is stale: a fresh run does not produce it"
        else
            echo "dry: $count fingerprints in $BASELINE are stale: a fresh run does not produce them"
        fi
        printf '%s\n' "$stale" | sed 's/^/  /'
        echo "hint: prune them and their reasons: \`just lint dry-baseline\`"
        status=1
    fi
fi

# A new clone is absent from the committed fingerprints. The baseline still
# fails it. The report carries the copies, which is what a maintainer needs to
# decide between a helper and a reason.
if [ -n "$REPORT" ]; then
    new=$(jq -r "$new_filter" "$REPORT")
    if [ -n "$new" ]; then
        count=$(printf '%s\n' "$new" | wc -l)
        if [ "$count" -eq 1 ]; then
            echo "dry: 1 clone is new: the baseline lacks its fingerprint"
        else
            echo "dry: $count clones are new: the baseline lacks their fingerprints"
        fi
        printf '%s\n' "$new"
        echo "hint: extract a shared helper, or mint it and add a reason: \`just lint dry-baseline\`"
        status=1
    fi
fi

missing=$(jq -r --slurpfile reasons "$REASONS" \
    '.fingerprints | keys - ($reasons[0] | keys) | .[]' "$BASELINE")
extra=$(jq -r --slurpfile baseline "$BASELINE" \
    'keys - ($baseline[0].fingerprints | keys) | .[]' "$REASONS")

if [ -n "$missing" ]; then
    count=$(printf '%s\n' "$missing" | wc -l)
    if [ "$count" -eq 1 ]; then
        echo "dry: 1 baseline entry has no reason: $missing"
    else
        echo "dry: $count baseline entries have no reason:"
        printf '%s\n' "$missing" | sed 's/^/  /'
    fi
    echo "hint: fix the clone, or add its reason to $REASONS"
    status=1
fi
if [ -n "$extra" ]; then
    count=$(printf '%s\n' "$extra" | wc -l)
    if [ "$count" -eq 1 ]; then
        echo "dry: 1 reason has no baseline entry: $extra"
    else
        echo "dry: $count reasons have no baseline entry:"
        printf '%s\n' "$extra" | sed 's/^/  /'
    fi
    echo "hint: the clone left the baseline; drop its reason from $REASONS"
    status=1
fi
if [ "$status" -ne 0 ]; then
    exit 1
fi

count=$(jq '.fingerprints | length' "$BASELINE")
if [ -n "$FRESH" ]; then
    echo "dry: $count clones tolerated, every one explained, and the baseline is fresh"
else
    echo "dry: $count clones tolerated, every one explained"
fi
