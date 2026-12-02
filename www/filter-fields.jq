# www/filter-fields.jq — merge the core filter-field registry with the fields
# a project declares, for www/generated/filter-fields.json.
#
# Input 0 is www/generated/cli.json (`mt _cli --json`), whose `fields` array
# is the core registry from `FIELDS` in crates/mindtape/src/model/fields.rs,
# each marked with whether `is_sort_field` in sort.rs accepts it.
#
# Input 1 is www/generated/config-resolved.json (`mt config show --resolved
# --json`), whose `config.tasks.fields` keys are the project's declarations:
# `kind` and every `x-<ns>` slot. `--sort` accepts each of them
# (`is_sort_field_with` takes a `reads_extras` name the declared type carries,
# and a declared root always does), so each is marked sortable. `kind` is the
# case that closed: it sorted, while the page read only the core registry and
# called it filter-only.
#
# A declared name reaches this merge whether or not a note names it, so a
# future core entry with the same name must not shadow it. The check below
# fails if one ever goes missing, rather than letting the page silently call a
# declared field filter-only again.
(.[0].fields) as $core
| (.[1].config.tasks.fields | keys) as $declared
| ($core | map(.name)) as $names
| {
    fields: (
      $core
      + [
          $declared[]
          | select(. as $name | $names | index($name) | not)
          | {name: ., sortable: true}
        ]
    ),
  }
| ($declared - (.fields | map(.name))) as $missing
| if ($missing | length) > 0 then
    error("filter-fields.jq: [tasks.fields] names missing from the registry: "
      + ($missing | join(", ")))
  else
    .
  end
