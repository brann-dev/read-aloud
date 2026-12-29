#!/usr/bin/env bash
# Makes every screenshot the brief lists, into ../shots/PAGE-STATE-THEME-SIZE.png.
# With an argument, only those whose name contains it: tools/shots.sh player
set -euo pipefail

here="$(cd "$(dirname "$0")/.." && pwd)"
only="${1:-}"
mkdir -p "$here/shots"

shot() { # page state theme width height
  local name="$1-$2-$3-$4x$5"
  [[ "$name" == *"$only"* ]] || return 0
  /usr/bin/chromium --headless=new --hide-scrollbars --disable-gpu \
    --window-size="$4,$5" --virtual-time-budget=1500 \
    --screenshot="$here/shots/$name.png" \
    "file://$here/$1.html?state=$2&theme=$3" 2>/dev/null
  [[ -s "$here/shots/$name.png" ]] || { echo "no screenshot: $name" >&2; exit 1; }
  echo "$name"
}

# Every state, large, light.
for s in welcome voices add almost-ready no-internet; do shot first-run "$s" light 1280 800; done
for s in library sheet link reading-in drop errors; do shot add "$s" light 1280 800; done
for s in playing catching-up voice sleep finished; do shot player "$s" light 1280 800; done

# Large, dark.
shot first-run voices dark 1280 800
shot add library dark 1280 800
shot add errors dark 1280 800
shot player playing dark 1280 800
shot player catching-up dark 1280 800

# The phone, light and dark.
for t in light dark; do
  shot first-run voices "$t" 390 844
  shot add library "$t" 390 844
  shot player playing "$t" 390 844
  shot player voice "$t" 390 844
done

# Beyond the brief: the whole text, one press from the player.
shot player whole-text light 1280 800
shot player whole-text dark 390 844
