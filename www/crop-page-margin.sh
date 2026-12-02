#!/usr/bin/env bash
# www/crop-page-margin.sh: trim the page margin around the hero's task SVG.
# The render carries the page margin the `task` show rule sets. The docs card
# frames it again. Rewrite only the root `viewBox` and width/height, leave
# every other byte alone, and fail on an SVG without the expected `typst-doc`
# root and page group. jq does the double arithmetic, and the hex round-trip
# keeps `printf`'s %.17g on the exact double, not on a long-double parse.
set -euo pipefail
export LC_ALL=C

[ $# -eq 1 ] || { echo "usage: crop-page-margin.sh <file.svg>" >&2; exit 1; }
file=$1

read -r im il wm wl hm hl < <(jq -Rrs '
  def one($re): capture($re) // ("crop-page-margin: not a one-page typst-doc SVG\n" | halt_error(1));
  one("<svg class=\"typst-doc\" viewBox=\"0 0 (?<w>[0-9.]+) (?<h>[0-9.]+)\" width=\"[0-9.]+pt\" height=\"[0-9.]+pt\"") as $root
  | one("<g class=\"typst-group\" transform=\"matrix\\(1 0 0 1 (?<x>[0-9.]+) [0-9.]+\\)\"") as $page
  | ($page.x | tonumber) as $x | ($root.w | tonumber) as $W | ($root.h | tonumber) as $H
  | ($x * 0.55) as $i
  | if $W <= 2 * $i or $H <= 2 * $i then ("crop-page-margin: the page margin is too large to crop\n" | halt_error(1))
    else [$i, $W - 2 * $i, $H - 2 * $i] | map([significand * 4503599627370496, logb]) | flatten | map(tostring) | @tsv
    end
' "$file")

fmt() { if [ "$1" -eq 0 ]; then printf 0; else printf '%.17g' "0x$(printf '%x' "$1")p$(($2 - 52))"; fi; }
inset=$(fmt "$im" "$il"); width=$(fmt "$wm" "$wl"); height=$(fmt "$hm" "$hl")

tmp="$file.crop"
jq -jRs --arg i "$inset" --arg w "$width" --arg h "$height" '
  sub("<svg class=\"typst-doc\" viewBox=\"0 0 [0-9.]+ [0-9.]+\" width=\"[0-9.]+pt\" height=\"[0-9.]+pt\"";
      "<svg class=\"typst-doc\" viewBox=\"\($i) \($i) \($w) \($h)\" width=\"\($w)pt\" height=\"\($h)pt\"")
' "$file" >"$tmp" && mv "$tmp" "$file"
