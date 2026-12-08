# taskwarrior.jq — map Taskwarrior's `task export` JSON into the canonical
# task-JSON schema `mt import` consumes (`crates/mindtape/src/model/canonical.rs`,
# SCHEMA_VERSION 1). Config-blind: `mt import` applies the project's own status
# legend and tag allow-list, and the project's own collector scores whatever
# `x-priority` record it declares.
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
# status date: `end` for a closed task, else `modified`, else `entry`.
# title/body: `description` becomes the title and a `== Summary` section, so an
#   imported task satisfies a Summary body-header rule.
# tags: `project` becomes one tag, verbatim, unioned with `tags`.
# due: the timestamp truncates to `YYYY-MM-DD` and lands in `extras.x-due`, the
#   date field a project declares. The canonical `due` key stays null, so the
#   project's own field is the only one the import writes.
# extras: `uuid`, `id`, `urgency`, `status`, `priority`, `annotations` and
#   `depends` carry through as `x-tw`. The core carries no `priority`, so the
#   raw letter rides along and a project scores it with its own collector.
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
  (.due | tw_date) as $due
  | {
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
    kind: null,
    estimate: {},
    links: [],
    tags: ((if .project then [.project] else [] end) + (.tags // [])),
    derived_tags: [],
    due: null,
    start: null,
    reviewed: null,
    body: ("== Summary\n\n" + ((.description // "") | esc_typ)),
    extras: (
      {
        "x-tw": {
          uuid: (.uuid // null),
          id: (.id // null),
          urgency: (.urgency // null),
          status: (.status // null),
          priority: (.priority // null),
          annotations: (.annotations // []),
          depends: (.depends // null),
        }
      }
      + (if $due then {"x-due": $due} else {} end)
    ),
  };

map(to_canonical)
