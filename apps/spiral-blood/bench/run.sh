#!/bin/sh
# Measures an app the way measure.py describes, 5 launches and one idle spell, about 20 seconds each.
#   bench/run.sh <App.app or program>...
# Each gets an empty home, a settings file that sends nothing, and no network or keychain (quiet.sb).
set -e
here="$(cd "$(dirname "$0")" && pwd)"
for app in "$@"; do
  case "$app" in /Applications/*) echo "not the installed copy: $app" >&2; exit 1 ;; esac
  home="$(mktemp -d)"
  mkdir -p "$home/Library" "$home/root"
  echo '{"schema":1,"modules":["wallpaper"],"picker_done":true,"last_module":"wallpaper","launch_at_login":false,"auto_update_check":false,"analytics_opt_out":true,"rename_choice":"declined"}' > "$home/root/spiral.json"
  program="$app"
  [ -d "$app" ] && program="$app/Contents/MacOS/$(plutil -extract CFBundleExecutable raw "$app/Contents/Info.plist")"
  echo "$app"
  echo "  on disk: $(du -sk "$app" | cut -f1) KB"
  printf '  '
  HOME="$home" CFFIXED_USER_HOME="$home" SPIRAL_ROOT="$home/root" python3 -I "$here/measure.py" "$program" 5
  rm -rf "$home"
done
