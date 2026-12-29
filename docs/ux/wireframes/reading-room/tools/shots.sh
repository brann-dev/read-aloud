#!/usr/bin/env bash
# Makes every screenshot the brief lists, into ../shots/. With words as arguments, only the
# shots whose name holds one of them: tools/shots.sh player-voice dark-390
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
profile=$(mktemp -d)
trap 'rm -rf -- "${profile:?}"' EXIT
only=("$@")

shot() {  # page state theme size
  local name="$1-$2-$3-$4" word wanted=0
  if ((${#only[@]})); then
    for word in "${only[@]}"; do [[ $name == *"$word"* ]] && wanted=1; done
    ((wanted)) || return 0
  fi
  /usr/bin/chromium --headless=new --hide-scrollbars --disable-gpu --user-data-dir="$profile" \
    --window-size="${4/x/,}" --virtual-time-budget=1500 --screenshot="$here/shots/$name.png" \
    "file://$here/$1.html?state=$2&theme=$3" >/dev/null 2>&1
  echo "$name"
}

for state in welcome voices add almost-ready no-internet; do shot first-run $state light 1280x800; done
for state in library sheet link reading-in drop errors; do shot add $state light 1280x800; done
for state in playing catching-up voice sleep finished; do shot player $state light 1280x800; done

shot first-run voices dark 1280x800
shot add library dark 1280x800
shot add errors dark 1280x800
shot player playing dark 1280x800
shot player catching-up dark 1280x800

for theme in light dark; do
  shot first-run voices $theme 390x844
  shot add library $theme 390x844
  shot player playing $theme 390x844
  shot player voice $theme 390x844
done
