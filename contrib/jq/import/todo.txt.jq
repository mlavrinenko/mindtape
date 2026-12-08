# todo.txt.jq — map a todo.txt file (https://github.com/todotxt/todo.txt) into
# the canonical task-JSON schema `mt import` consumes
# (`crates/mindtape/src/model/canonical.rs`, SCHEMA_VERSION 1). Config-blind,
# like taskwarrior.jq and github.jq.
#
# todo.txt is a line format, so the input is a JSON array of its non-empty
# lines. Split the file first:
#
#   jq -R -s 'split("\n") | map(select(length > 0))' todo.txt \
#     | jq -f contrib/jq/import/todo.txt.jq | mt import
#
# A line reads `x 2026-06-03 (A) 2026-06-01 Call Mom +Family @iPhone
# due:2026-06-05`: the `x` completion marker, the completion date, the priority
# and the creation date, each optional and in that order, then the description.
#
# A computed or empty field (`id`, `file`, `derived_tags`, …) defaults when
# omitted. The branches below still emit every key, for readability.

# docs:slice import-adapters/todotxt-map
# status: an `x ` prefix means done, its absence proposed, the legend `mt init`
#   writes. todo.txt has no third state, so this filter never emits cancelled.
# status date: the completion date when done, else the creation date. A line
#   with neither emits null.
# due: a `due:YYYY-MM-DD` token becomes `extras.x-due`, the date field a project
#   declares, and leaves the title. Every other `key:value` token stays in the
#   title. The canonical `due` key stays null, so the project's own field is the
#   only one the import writes.
# title/body: the description, with the prefix, the `+project` words and the
#   `due:` token stripped, becomes the title and a `== Summary` section. An
#   `@context` word stays in the title.
# tags: the `+project` words.
# extras: the raw priority letter, the `@context` words and every other
#   `key:value` token carry through as `x-todotxt`. The core carries no
#   `priority`, so a project scores the letter with its own collector.
# body: `#` and `\` are escaped, so a description with `#123` compiles.
# docs:end

# Neutralise the two characters that break Typst compilation when spliced
# into markup verbatim: a literal `\` (escape char) doubles up so it still
# reads as one literal backslash, then `#` (opens code mode) gets escaped.
def esc_typ:
  (split("\\") | join("\\\\")) | (split("#") | join("\\#"));

def trimmed_date(text):
  (text // "") | rtrimstr(" ") | if . == "" then null else . end;

# Split one todo.txt line into its structural parts. The "completed" capture
# is the completion date ONLY when the line also carries the `x ` marker;
# otherwise it is really the creation date (the one date slot a not-done
# line can have before its description), reassigned below.
def parse_todotxt:
  capture(
    "^(?<done>x )?(?<completed>\\d{4}-\\d{2}-\\d{2} )?(?:\\((?<priority>[A-Z])\\) )?(?<created>\\d{4}-\\d{2}-\\d{2} )?(?<desc>.*)$"
  ) as $m
  | ($m.done != null) as $done
  | {
      done: $done,
      priority: $m.priority,
      completed: (if $done then trimmed_date($m.completed) else null end),
      created: (
        if $done
        then trimmed_date($m.created)
        else trimmed_date($m.created // $m.completed)
        end
      ),
      desc: $m.desc,
    };

# `+project` tags: lifted into `tags`, stripped from the title.
def desc_tags: [scan("\\+\\S+")] | map(ltrimstr("+"));

# `@context` markers: lifted into the `x-todotxt` extra; left verbatim in
# the title (see the mapping-decision comment above).
def desc_contexts: [scan("@\\S+")] | map(ltrimstr("@"));

# `due:YYYY-MM-DD`: the one `key:value` token this filter understands.
def desc_due:
  (capture("(?:^|\\s)due:(?<date>\\d{4}-\\d{2}-\\d{2})(?:\\s|$)"; "g")? | .date) // null;

# Every other `key:value` token, `due:` excluded (it has its own canonical
# field above) — carried losslessly, since none has a canonical home.
def desc_other_kv:
  [scan("(?:^|\\s)([A-Za-z][\\w-]*):(\\S+)")]
  | map(select(.[0] != "due"))
  | map({(.[0]): .[1]});

def desc_title:
  gsub("\\+\\S+"; "")
  | gsub("(?:^|(?<=\\s))due:\\d{4}-\\d{2}-\\d{2}(?=\\s|$)"; "")
  | gsub("\\s+"; " ")
  | ltrimstr(" ")
  | rtrimstr(" ");

def to_canonical:
  parse_todotxt as $t
  | ($t.desc | desc_tags) as $tags
  | ($t.desc | desc_contexts) as $contexts
  | ($t.desc | desc_due) as $due
  | ($t.desc | desc_other_kv) as $other_kv
  | ($t.desc | desc_title) as $title
  | {
      id: "",
      file: "",
      title: $title,
      status: {
        name: (if $t.done then "done" else "proposed" end),
        date: (if $t.done then ($t.completed // $t.created) else $t.created end),
        note: null,
      },
        kind: null,
      estimate: {},
      links: [],
      tags: $tags,
      derived_tags: [],
      due: null,
      start: null,
      reviewed: null,
      body: ("== Summary\n\n" + ($title | esc_typ)),
      extras: (
        {
          "x-todotxt": {
            priority: $t.priority,
            contexts: $contexts,
            kv: (reduce $other_kv[] as $pair ({}; . + $pair)),
          }
        }
        + (if $due then {"x-due": $due} else {} end)
      ),
    };

map(to_canonical)
