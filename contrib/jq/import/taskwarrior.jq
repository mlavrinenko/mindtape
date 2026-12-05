# taskwarrior.jq — map Taskwarrior's `task export` JSON into the canonical
# task-JSON schema `mt import` consumes (`crates/mindtape/src/model/canonical.rs`,
# SCHEMA_VERSION 1). Config-blind: `mt import` applies the project's own status
# legend, tag allow-list and priority scale.
#
# Usage:
#   task export | jq -f contrib/jq/import/taskwarrior.jq | mt import
#
# A computed or empty field (`id`, `file`, `derived_tags`, …) defaults when
# omitted. The branches below still emit every key, for readability.

# docs:slice import-adapters/taskwarrior-map
# status: pending -> proposed, completed -> done, deleted -> cancelled, the
#   legend `mt init` writes. Any other status passes through, and `mt import`
#   reports it as out of legend unless `--map` renames it.
def tw_status_map: {"pending": "proposed", "completed": "done", "deleted": "cancelled"};
# priority: H -> 8, M -> 5, L -> 2. A task with no priority emits null.
def tw_priority_map: {"H": 8, "M": 5, "L": 2};
# status date: `end` for a closed task, else `modified`, else `entry`.
# title/body: `description` becomes the title and a `== Summary` section, so an
#   imported task satisfies a Summary body-header rule.
# tags: `project` becomes one tag, verbatim, unioned with `tags`.
# due: the timestamp truncates to `YYYY-MM-DD`.
# extras: `uuid`, `id`, `urgency`, `status`, `annotations` and `depends` carry
#   through as `x-tw`.
# body: `#` and `\` are escaped, so a description with `#123` compiles.
# docs:end

# Neutralise the two characters that break Typst compilation when spliced
# into markup verbatim: a literal `\` (escape char) doubles up so it still
# reads as one literal backslash, then `#` (opens code mode) gets escaped.
def esc_typ:
  (split("\\") | join("\\\\")) | (split("#") | join("\\#"));

# Taskwarrior's basic ISO-8601 UTC stamp ("YYYYMMDDTHHMMSSZ") -> "YYYY-MM-DD".
def tw_date:
  if . == null or (. | length) < 8 then null
  else .[0:4] + "-" + .[4:6] + "-" + .[6:8]
  end;

def tw_status_date:
  if .status == "completed" or .status == "deleted"
  then (.end // .modified // .entry)
  else (.modified // .entry)
  end | tw_date;

def to_canonical:
  {
    id: "",
    file: "",
    title: (.description // ""),
    status: (
      if .status then
        {
          name: (tw_status_map[.status] // .status),
          date: tw_status_date,
          note: null,
        }
      else null end
    ),
    priority: (if .priority then (tw_priority_map[.priority] // null) else null end),
    difficulty: null,
    kind: null,
    estimate: {},
    links: [],
    tags: ((if .project then [.project] else [] end) + (.tags // [])),
    derived_tags: [],
    due: (.due | tw_date),
    start: null,
    reviewed: null,
    body: ("== Summary\n\n" + ((.description // "") | esc_typ)),
    extras: {
      "x-tw": {
        uuid: (.uuid // null),
        id: (.id // null),
        urgency: (.urgency // null),
        status: (.status // null),
        annotations: (.annotations // []),
        depends: (.depends // null),
      }
    },
  };

map(to_canonical)
