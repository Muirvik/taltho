#!/bin/sh
# Keeps Smidvi on your own iPhone or iPad working. An app signed with a free Apple account
# stops after 7 days. This builds and installs it again in time, without opening Xcode.
#
#   sh ios/renew.sh                       renew when fewer than 3 days are left
#   sh ios/renew.sh --now                 renew now
#   sh ios/renew.sh --status              until when the app works
#   sh ios/renew.sh --hourly DEVICE TEAM  check every hour from now on (a LaunchAgent)
#   sh ios/renew.sh --stop                no longer check; the app stays on the device
#
# DEVICE is the identifier from `xcrun devicectl list devices`, TEAM the one of your Apple account.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
app=com.smidvi.renew
home="$HOME/Library/Application Support/smidvi-renew"
agent="$HOME/Library/LaunchAgents/$app.plist"
days=${SMIDVI_RENEW_DAYS:-3}
PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
export PATH

say() { printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M')" "$*"; }
seconds() { date -j -u -f '%Y-%m-%dT%H:%M:%SZ' "$1" +%s 2>/dev/null || echo 0; }
ends_at() { security cms -D -i "$1" 2>/dev/null | plutil -extract ExpirationDate raw -o - - 2>/dev/null || true; }
fail() {
  say "Failed: $*"
  # Only worth a message when there is little time left.
  if [ "$left" -lt 172800 ] && [ -z "$(find "$home/told" -mmin -1200 2>/dev/null)" ]; then
    : >"$home/told"
    osascript -e 'display notification "Connect and unlock the device, then run ios/renew.sh --now." with title "Smidvi on your iPhone stops soon"' >/dev/null 2>&1 || true
  fi
  exit 1
}

mkdir -p "$home"
ends=$(cat "$home/ends" 2>/dev/null || true)
left=$(($(seconds "${ends:-none}") - $(date +%s)))

case ${1:-} in
--status)
  [ -n "$ends" ] || { echo "Not installed by this script yet."; exit 1; }
  echo "The app works until $ends ($((left / 86400)) days left)."
  exit ;;
--stop)
  launchctl bootout "gui/$(id -u)/$app" 2>/dev/null || true
  rm -f "$agent"
  echo "Stopped. The app works until ${ends:-an unknown day}."
  exit ;;
--hourly)
  [ $# -eq 3 ] || { sed -n 2,13p "$0"; exit 2; }
  case "$2$3" in *[!A-Za-z0-9-]*) echo "A device or team has only letters, numbers and dashes." >&2; exit 2 ;; esac
  printf '%s\n' "$2" >"$home/device"
  printf '%s\n' "$3" >"$home/team"
  mkdir -p "$HOME/Library/LaunchAgents"
  xml() { printf '%s' "$1" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g'; }
  cat >"$agent" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>$app</string>
<key>ProgramArguments</key><array><string>/bin/sh</string><string>$(xml "$here/renew.sh")</string></array>
<key>StartInterval</key><integer>3600</integer>
<key>ProcessType</key><string>Background</string>
<key>StandardOutPath</key><string>$(xml "$home/log.txt")</string>
<key>StandardErrorPath</key><string>$(xml "$home/log.txt")</string>
</dict></plist>
PLIST
  plutil -lint "$agent" >/dev/null
  launchctl bootout "gui/$(id -u)/$app" 2>/dev/null || true
  launchctl bootstrap "gui/$(id -u)" "$agent"
  echo "Smidvi is checked every hour while this Mac is awake. Log: $home/log.txt"
  exit ;;
--now) left=0 ;;
"") ;;
*) sed -n 2,13p "$0"; exit 2 ;;
esac

[ "$left" -lt $((days * 86400)) ] || exit 0
device=$(cat "$home/device" 2>/dev/null || true)
team=$(cat "$home/team" 2>/dev/null || true)
[ -n "$device" ] && [ -n "$team" ] || fail "run ios/renew.sh --hourly DEVICE TEAM once"
[ -d "$here/Smidvi.xcodeproj" ] || fail "run ios/build.sh once"
mkdir "$home/busy" 2>/dev/null || { [ -n "$(find "$home/busy" -maxdepth 0 -mmin +60)" ] || exit 0; }
trap 'rmdir "$home/busy" 2>/dev/null || true' EXIT
[ "$(stat -f %z "$home/log.txt" 2>/dev/null || echo 0)" -lt 500000 ] || : >"$home/log.txt"
xcrun devicectl list devices 2>/dev/null | grep -F "$device" | grep -v unavailable | grep -qE 'connected|available' || fail "the device is not reachable"

# The signing key and the Apple account are in there. The next hour is another chance.
security show-keychain-info >/dev/null 2>&1 || fail "the keychain is locked; unlock this Mac"

# Xcode keeps using a profile that is almost over, so those of this app make room for a new one.
bundle=$(sed -n 's/^ *PRODUCT_BUNDLE_IDENTIFIER: *"\{0,1\}\([A-Za-z0-9.-]*\)"\{0,1\} *$/\1/p' "$here/project.yml" | head -1)
profiles="$HOME/Library/Developer/Xcode/UserData/Provisioning Profiles"
mkdir -p "$home/old"
for p in "$profiles"/*.mobileprovision; do
  [ -f "$p" ] && [ -n "$bundle" ] || continue
  id=$(security cms -D -i "$p" 2>/dev/null | plutil -extract Entitlements.application-identifier raw -o - - 2>/dev/null || true)
  [ "$id" != "$team.$bundle" ] || mv "$p" "$home/old/"
done

say "Building"
build="$home/build"
if ! xcodebuild build -quiet -project "$here/Smidvi.xcodeproj" -scheme Smidvi -configuration Debug \
  -destination "id=$device" -derivedDataPath "$build" -allowProvisioningUpdates \
  DEVELOPMENT_TEAM="$team" CODE_SIGN_STYLE=Automatic >"$home/build.txt" 2>&1; then
  for p in "$home/old"/*.mobileprovision; do [ -f "$p" ] && mv "$p" "$profiles/"; done
  grep -m3 'error:' "$home/build.txt" || true
  fail "the app could not be built, see $home/build.txt"
fi
made="$build/Build/Products/Debug-iphoneos/Smidvi.app"
new=$(ends_at "$made/embedded.mobileprovision")
[ "$(seconds "$new")" -gt "$(date +%s)" ] || fail "the new signature has no valid end"
xcrun devicectl device install app --device "$device" "$made" >"$home/install.txt" 2>&1 || fail "the app could not be installed, see $home/install.txt"
printf '%s\n' "$new" >"$home/ends"
rm -rf "$home/old" "$home/told"
say "Installed. The app works until $new."
