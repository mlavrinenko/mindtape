#!/usr/bin/env bash
# www/lsp-capture.sh: what the Typst language server shows on a task file.
# www/generate.sh runs it as `lsp-capture.sh <repo> <out>`: it speaks LSP to
# `tinymist lsp` and writes <out>/lsp.json with the fields offered inside
# `task.with(...)` and the diagnostics on the same file. The build fails when
# tinymist doesn't offer a field, misses the timeout, or reports a problem
# outside the task file or none in it. The deleted Python script's header (in
# git history) holds the long-form notes on the fixture, install, fonts and
# cache.
set -eo pipefail

FIXTURE=examples/lsp
TASK=tasks/fix-the-login-redirect.typ
CURSOR='// docs:cursor'
TIMEOUT=60
tmp=
fail() {
  if [ -f "$tmp/tinymist.log" ]; then tail -n 20 "$tmp/tinymist.log" >&2; fi
  printf 'lsp-capture: %s\n' "$1" >&2
  exit 1
}
[ "$#" -eq 2 ] || { printf 'usage: lsp-capture.sh <repo> <out>\n' >&2; exit 2; }
repo=$(cd "$1" && pwd -P); out=$(realpath -m -- "$2"); project=$(cd "$repo/$FIXTURE" && pwd -P)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"; [ -z "${SRV_PID:-}" ] || kill "$SRV_PID" 2>/dev/null || :' EXIT
[ -x "$repo/target/debug/mt" ] || fail "no executable at $repo/target/debug/mt"
MINDTAPE_DATA_HOME="$tmp/data" MINDTAPE_CONFIG_HOME='' "$repo/target/debug/mt" install --no-defaults --no-schema --no-completions >/dev/null || fail "mt install failed"
[ -d "$tmp/data/typst/packages" ] || fail "mt install wrote no package directory at $tmp/data/typst/packages"
unset TYPST_PACKAGE_PATH TYPST_PACKAGE_CACHE_PATH TYPST_FONT_PATHS TYPST_ROOT
export XDG_DATA_HOME="$tmp/data" XDG_CACHE_HOME="$tmp/cache"
coproc SRV { exec tinymist lsp --ignore-system-fonts 2>"$tmp/tinymist.log"; }

next_id=0; declare -A published=(); MSG=
send() {
  local LC_ALL=C
  [ -n "${SRV[1]:-}" ] || fail "tinymist exited"
  printf 'Content-Length: %d\r\n\r\n%s' "${#1}" "$1" 1>&"${SRV[1]}" 2>/dev/null || fail "tinymist exited"
}
read_message() {
  local line length='' status remaining
  while :; do
    remaining=$((deadline - SECONDS)); [ "$remaining" -gt 0 ] || fail "tinymist sent nothing for ${TIMEOUT}s"
    status=0; IFS= read -r -t "$remaining" line <&"${SRV[0]}" || status=$?
    if [ "$status" -ne 0 ]; then
      [ "$status" -gt 128 ] && fail "tinymist sent nothing for ${TIMEOUT}s"
      fail "tinymist exited"
    fi
    line=${line%$'\r'}
    [ -z "$line" ] && break
    case "${line,,}" in content-length:*) length=${line#*:}; length=${length//[!0-9]/} ;; esac
  done
  [ -n "$length" ] || fail "tinymist sent no Content-Length"
  remaining=$((deadline - SECONDS)); [ "$remaining" -gt 0 ] || fail "tinymist sent nothing for ${TIMEOUT}s"
  MSG=$(timeout "$remaining" head -c "$length" <&"${SRV[0]}") || fail "tinymist sent nothing for ${TIMEOUT}s"
}
take() {
  local method uri id items result=null
  read_message
  method=$(jq -r '.method // empty' <<<"$MSG") || fail "tinymist sent invalid JSON"
  if [ "$method" = textDocument/publishDiagnostics ]; then
    uri=$(jq -r '.params.uri' <<<"$MSG") || fail "tinymist sent invalid JSON"
    published[$uri]=$(jq -c '.params.diagnostics' <<<"$MSG") || fail "tinymist sent invalid JSON"
  elif [ -n "$method" ] && jq -e 'has("id")' >/dev/null <<<"$MSG"; then
    id=$(jq -c '.id' <<<"$MSG"); items=$(jq -c '(.params.items // []) | length' <<<"$MSG") || items=0
    [ "$items" -gt 0 ] && result=$(jq -c '[.params.items[] | null]' <<<"$MSG")
    send "$(jq -cn --argjson id "$id" --argjson result "$result" '{jsonrpc: "2.0", id: $id, result: $result}')"
  fi
}
request() {
  local method=$1 params=$2 id=$((next_id + 1)); next_id=$id; deadline=$((SECONDS + TIMEOUT))
  send "$(jq -cn --argjson id "$id" --arg method "$method" --argjson params "$params" '{jsonrpc: "2.0", id: $id, method: $method, params: $params}')"
  while :; do
    take
    jq -e --argjson id "$id" 'has("id") and .id == $id and (has("method") | not)' >/dev/null <<<"$MSG" || continue
    jq -e 'has("error")' >/dev/null <<<"$MSG" && fail "$method: $(jq -c '.error' <<<"$MSG")"
    RESULT=$(jq -c '.result' <<<"$MSG") || fail "tinymist sent invalid JSON"
    return 0
  done
}
wait_for_diagnostics() {
  local d
  deadline=$((SECONDS + TIMEOUT))
  while :; do
    for d in "${published[@]}"; do [ "$d" = '[]' ] || return 0; done
    take
  done
}
diagnose() {
  local uri entries path out='[]'
  for uri in "${!published[@]}"; do
    entries=${published[$uri]}
    [ "$entries" != '[]' ] || continue
    path=$(jq -rn --arg uri "$uri" '$uri | @urid') || fail "tinymist sent invalid URI"
    [ "$path" = "file://$project/$TASK" ] || fail "tinymist reported $(jq -r '.[0].message' <<<"$entries") on $uri, not on $TASK"
    out=$(jq -c --argjson out "$out" --arg file "$TASK" --argjson entries "$entries" '
      $out + [$entries[] | {file: $file, line: (.range.start.line + 1),
        column: (.range.start.character + 1), end_line: (.range.end.line + 1),
        end_column: (.range.end.character + 1),
        severity: ({"1": "error", "2": "warning", "3": "info", "4": "hint"}["\(.severity)"] // "error"),
        message: .message}]' <<<null) || fail "tinymist sent invalid diagnostics"
  done
  [ "$out" != '[]' ] || fail "tinymist reported nothing on $TASK"
  jq -c 'sort_by([.line, .column, .message])' <<<"$out"
}
mapfile -t lines <"$project/$TASK"; hits=()
for i in "${!lines[@]}"; do
  t=${lines[i]%$'\r'}; t=${t#"${t%%[![:space:]]*}"}; t=${t%"${t##*[![:space:]]}"}
  [ "$t" = "$CURSOR" ] && hits+=("$i")
done
[ "${#hits[@]}" -eq 1 ] || fail "$TASK needs one \`$CURSOR\` line, found ${#hits[@]}"
cursor_line=${hits[0]}; prefix=${lines[cursor_line]%%"$CURSOR"*}; column=${#prefix}; lines[cursor_line]=$prefix
{
  for i in "${!lines[@]}"; do [ "$i" -eq 0 ] || printf '\n'; printf '%s' "${lines[i]%$'\r'}"; done
  if [ -s "$project/$TASK" ] && [ -z "$(tail -c 1 "$project/$TASK")" ]; then printf '\n'; fi
} >"$tmp/source.typ"
root_uri="file://$(jq -rn --arg p "$project" '$p | @uri | gsub("%2F"; "/")')"
task_uri="file://$(jq -rn --arg p "$project/$TASK" '$p | @uri | gsub("%2F"; "/")')"
request initialize "$(jq -cn --argjson pid "$$" --arg uri "$root_uri" '{processId: $pid, rootUri: $uri, capabilities: {textDocument: {publishDiagnostics: {}}}}')"
server=$(jq -r '(.serverInfo.name // "tinymist") + " " + (.serverInfo.version // "") | gsub("^\\s+|\\s+$"; "")' <<<"$RESULT") || fail "tinymist sent invalid JSON"
send '{"jsonrpc": "2.0", "method": "initialized", "params": {}}'
send "$(jq -cn --arg uri "$task_uri" --rawfile text "$tmp/source.typ" '{jsonrpc: "2.0", method: "textDocument/didOpen", params: {textDocument: {uri: $uri, languageId: "typst", version: 1, text: $text}}}')"
request textDocument/completion "$(jq -cn --arg uri "$task_uri" --argjson line "$cursor_line" --argjson character "$column" '{textDocument: {uri: $uri}, position: {line: $line, character: $character}}')"
offered=$(jq -c '(if type == "object" then .items else . end) // [] | map(. as $i | ($i.textEdit.newText // $i.insertText // "") as $e | select($i.kind == 5 and ($e | startswith($i.label + ":"))) | $i.label) | unique' <<<"$RESULT") || fail "tinymist sent invalid completion"
[ "$offered" != '[]' ] || fail "tinymist offered no field at the cursor in $TASK"
wait_for_diagnostics; diagnostics=$(diagnose)
request shutdown null
send '{"jsonrpc": "2.0", "method": "exit", "params": null}'
timeout "$TIMEOUT" tail --pid="$SRV_PID" -f /dev/null || fail "tinymist did not exit within ${TIMEOUT}s"
wait "$SRV_PID" 2>/dev/null || :
jq -n --arg server "$server" --arg file "$TASK" --rawfile source "$tmp/source.typ" \
  --argjson line "$((cursor_line + 1))" --argjson column "$((column + 1))" \
  --argjson items "$offered" --argjson diagnostics "$diagnostics" \
  '{server: $server, file: $file, source: $source, line: $line, column: $column,
    items: $items, diagnostics: $diagnostics}' >"$out/lsp.json"
