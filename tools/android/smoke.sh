#!/usr/bin/env bash
# The Android app's smoke test in an emulator (.github/workflows/android.yml): both editions'
# debug APKs installed and started, a download from the lab server run with the app in the
# background, and its notification read twice to see it move; the Play edition refusing a
# YouTube address. Screenshots, the notifications and the app's log go to $OUT.
#
#   tools/android/smoke.sh <full.apk> <play.apk> <out folder>
#
# Needs adb with one emulator, and mdm-labserver listening on the host's 127.0.0.1:8090 (the
# emulator's 10.0.2.2).
set -euo pipefail

FULL_APK=$1
PLAY_APK=$2
OUT=$3
mkdir -p "$OUT"

PKG=com.misterdownloadmanager.android.debug
ACTIVITY=com.misterdownloadmanager.android.MainActivity
TEST=com.misterdownloadmanager.android.TEST_DOWNLOAD
# 48 MB at 256 KB/s over one connection: still running for the whole test. The lab server's rate
# is per connection, so without max_conns MDM's several connections finished it in ~20 s, before
# the second look at the notification (CI run 46209215041).
FILE_URL="http://10.0.2.2:8090/gen/48M/smoke.bin?rate=256K&max_conns=1"

shot() { adb exec-out screencap -p > "$OUT/$1.png"; }
fail() { echo "FAIL: $*" >&2; exit 1; }

# The app's own notifications, as the system holds them (text and progress).
notes() {
  adb shell dumpsys notification --noredact \
    | awk -v pkg="$PKG" '/NotificationRecord/ { keep = index($0, "pkg=" pkg) > 0 } keep' \
    | grep -E 'android\.(title|text|progress|subText)=' || true
}

# The progress figure of the download's own notification (its title is the file's name), never the
# summary's or "Download complete"'s (both carry progress 0); 100 once that file's download is
# complete, so a download that finished in the background counts as moving.
progress() {
  notes | awk '
    /android\.title=/ { t = $0 }
    /android\.text=/ && t ~ /Download complete/ && $0 ~ /smoke\.bin/ { done = 1 }
    /android\.progress=/ && t ~ /smoke\.bin/ && p == "" { match($0, /[0-9]+/); p = substr($0, RSTART, RLENGTH) }
    END { if (done) print 100; else if (p != "") print p }'
}

app_log() {
  adb shell run-as "$PKG" sh -c 'find files -name "*.log" -exec cat {} +' 2>/dev/null || true
}

wait_for() { # seconds, then a command that must succeed
  local left=$1; shift
  until "$@"; do
    left=$((left - 1))
    [ "$left" -gt 0 ] || return 1
    sleep 1
  done
}

echo "== the full edition"
adb install -r "$FULL_APK"
adb shell pm grant "$PKG" android.permission.POST_NOTIFICATIONS || true
adb logcat -c
adb shell am start -W -n "$PKG/$ACTIVITY"
wait_for 60 sh -c "adb shell pidof $PKG >/dev/null" || fail "the app didn't start"
# The first frames (fonts, the list) before the first picture.
sleep 15
adb shell pidof "$PKG" >/dev/null || fail "the app ended after starting"
shot 01-started

echo "== a download, then the app in the background"
adb shell am start -n "$PKG/$ACTIVITY" --es "$TEST" "$FILE_URL"
wait_for 60 sh -c "[ -n \"\$(adb shell dumpsys notification --noredact | grep -F 'pkg=$PKG' | head -1)\" ]" \
  || fail "no notification for the download"
sleep 5
shot 02-downloading
adb shell input keyevent KEYCODE_HOME
sleep 3
adb shell dumpsys activity activities | grep -E 'mResumedActivity|topResumedActivity' > "$OUT/top-activity.txt" || true
grep -q "$PKG" "$OUT/top-activity.txt" && fail "the app is still in front"
first=$(progress)
notes > "$OUT/notification-1.txt"
sleep 8
second=$(progress)
notes > "$OUT/notification-2.txt"
echo "progress in the background: $first% then $second%"
[ -n "$first" ] && [ -n "$second" ] || fail "the notification shows no progress"
[ "$first" -lt 100 ] || fail "the download was already complete before the test looked (the test's file is too fast)"
[ "$second" -gt "$first" ] || fail "the notification didn't move while the app was in the background ($first -> $second)"
adb shell cmd statusbar expand-notifications
sleep 2
shot 03-notification-in-background
adb shell cmd statusbar collapse
adb shell dumpsys jobscheduler | grep -F -A4 "$PKG" > "$OUT/jobs.txt" || true
grep -qi "user-initiated\|USER_INITIATED\|ui=true\|isUserInitiated" "$OUT/jobs.txt" \
  && echo "a user-initiated data transfer job runs" \
  || echo "note: no user-initiated job line in dumpsys (see jobs.txt)"
# Back to the app: its list goes on from where it was.
adb shell am start -n "$PKG/$ACTIVITY"
sleep 5
shot 04-back-in-front

echo "== turned, and on a tablet's screen: the same app goes on (no restart, no crash)"
pid=$(adb shell pidof "$PKG" | tr -d '\r')
adb shell settings put system accelerometer_rotation 0
adb shell settings put system user_rotation 1
sleep 5
shot 05-landscape
adb shell settings put system user_rotation 0
# A 10-inch tablet's screen (800 x 1280 dp), as a large screen or an unfolded phone gives it.
adb shell wm size 1600x2560
adb shell wm density 320
sleep 6
shot 06-tablet
adb shell settings put system user_rotation 1
sleep 5
shot 07-tablet-landscape
adb shell settings put system user_rotation 0
adb shell wm size reset
adb shell wm density reset
sleep 4
now=$(adb shell pidof "$PKG" | tr -d '\r')
[ -n "$now" ] || fail "the app ended when the screen turned or grew"
[ "$now" = "$pid" ] || fail "the app was started again when the screen turned or grew ($pid -> $now)"
app_log > "$OUT/full-app.log"
adb logcat -d > "$OUT/full-logcat.txt" || true
adb uninstall "$PKG"

echo "== the Play edition: a YouTube address refused"
adb install -r "$PLAY_APK"
adb shell pm grant "$PKG" android.permission.POST_NOTIFICATIONS || true
adb shell am start -W -n "$PKG/$ACTIVITY"
wait_for 60 sh -c "adb shell pidof $PKG >/dev/null" || fail "the Play edition didn't start"
sleep 15
adb shell am start -n "$PKG/$ACTIVITY" --es "$TEST" "https://www.youtube.com/watch?v=aqz-KE-bpKQ"
sleep 6
shot 08-play-refuses-youtube
app_log > "$OUT/play-app.log"
adb logcat -d > "$OUT/play-logcat.txt" || true
grep -q "doesn't download from" "$OUT/play-app.log" || fail "the Play edition didn't refuse the YouTube address"
notes > "$OUT/play-notifications.txt"
[ -s "$OUT/play-notifications.txt" ] && fail "the Play edition started a download for YouTube"
adb shell pidof "$PKG" >/dev/null || fail "the Play edition ended"
adb uninstall "$PKG"
echo "smoke test passed"
