# github.jq — map `gh issue list --json
# number,title,body,state,labels,assignees,createdAt,url` output into the
# canonical task-JSON schema `mt import` consumes
# (`crates/mindtape/src/model/canonical.rs`, SCHEMA_VERSION 1). Config-blind,
# like taskwarrior.jq.
#
# Usage:
#   gh issue list --json number,title,body,state,labels,assignees,createdAt,url \
#     | jq -f contrib/jq/import/github.jq | mt import
#
# A computed or empty field (`id`, `file`, `derived_tags`, …) defaults when
# omitted. The branches below still emit every key, for readability.

# docs:slice import-adapters/github-map
# status: GitHub's `state` is GraphQL-cased, so it lower-cases first. open ->
#   proposed, closed -> done, the legend `mt init` writes. Any other state
#   passes through, and `mt import` reports it as out of legend unless `--map`
#   renames it.
def gh_status_map: {"open": "proposed", "closed": "done"};
# status date: `createdAt`, the only timestamp this field set carries. It is
#   also `start`, so a closed issue reads as if it closed the moment it opened.
#   Add `closedAt` to the `--json` flags and to this program for a real date.
# title/body: pass through verbatim. A GitHub body is already prose, so no
#   Summary section is synthesized.
# labels: each label's `name` becomes a tag. Its id and colour are dropped.
# start: the date part of `createdAt`.
# extras: `number`, `url` and `assignees` carry through as `x-gh`.
# body: `#` and `\` are escaped, so a Markdown heading compiles.
# docs:end

# Neutralise the two characters that break Typst compilation when spliced
# into markup verbatim: a literal `\` (escape char) doubles up so it still
# reads as one literal backslash, then `#` (opens code mode) gets escaped.
def esc_typ:
  (split("\\") | join("\\\\")) | (split("#") | join("\\#"));

def gh_date: if . then .[0:10] else null end;

def to_canonical:
  {
    id: "",
    file: "",
    title: (.title // ""),
    status: (
      if .state then
        {
          name: (gh_status_map[(.state | ascii_downcase)] // .state),
          date: (.createdAt | gh_date),
          note: null,
        }
      else null end
    ),
    priority: null,
    difficulty: null,
    kind: null,
    estimate: {},
    links: [],
    tags: [.labels[]?.name],
    derived_tags: [],
    due: null,
    start: (.createdAt | gh_date),
    reviewed: null,
    body: ((.body // "") | esc_typ),
    extras: {
      "x-gh": {
        number: (.number // null),
        url: (.url // null),
        assignees: [.assignees[]?.login],
      }
    },
  };

map(to_canonical)
