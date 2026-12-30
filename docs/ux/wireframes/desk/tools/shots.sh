#!/usr/bin/env bash
# Makes every screenshot the brief lists, in shots/, named PAGE-STATE-THEME-SIZE.png.
# Usage: tools/shots.sh [FILTER]   (only the names that contain FILTER)
#
# Headless Chromium is never narrower than 500 px and its page is lower than its window,
# so the page is shown at its exact size in tools/frame.html and cut out of the picture.
set -euo pipefail
here="$(cd "$(dirname "$0")/.." && pwd)"
filter="${1:-}"
tmp="$(mktemp -d)"
trap 'rm -rf "${tmp:?}"' EXIT
mkdir -p "$here/shots"

shot() { # PAGE STATE THEME SIZE
  local name="$1-$2-$3-$4"
  [[ "$name" == *"$filter"* ]] || return 0
  /usr/bin/chromium --headless=new --hide-scrollbars --disable-gpu --user-data-dir="$tmp/profile" \
    --window-size=1300,960 --virtual-time-budget=1500 --screenshot="$tmp/$name.png" \
    "file://$here/tools/frame.html#$4,$1.html?state=$2&theme=$3" 2>/dev/null
  magick "$tmp/$name.png" -crop "$4+0+0" +repage "$here/shots/$name.png"
  echo "$name"
}

desktop=1280x800
phone=390x844

for s in welcome voices add almost-ready no-internet; do shot first-run "$s" light "$desktop"; done
for s in library sheet link reading-in drop errors; do shot add "$s" light "$desktop"; done
for s in playing catching-up voice sleep finished; do shot player "$s" light "$desktop"; done
for s in menu sheet replace saving stopped saved no-room; do shot save "$s" light "$desktop"; done
for s in choose its-voices too-slow on-its-way in-use from-player remove behind no-card first-time card-gone; do shot sets "$s" light "$desktop"; done
for s in empty add refused list change; do shot words "$s" light "$desktop"; done

shot first-run voices dark "$desktop"
shot add library dark "$desktop"
shot add errors dark "$desktop"
shot player playing dark "$desktop"
shot player catching-up dark "$desktop"
shot save sheet dark "$desktop"
shot save saving dark "$desktop"
shot sets choose dark "$desktop"
shot words list dark "$desktop"

for t in light dark; do
  shot first-run voices "$t" "$phone"
  shot add library "$t" "$phone"
  shot player playing "$t" "$phone"
  shot player voice "$t" "$phone"
done
