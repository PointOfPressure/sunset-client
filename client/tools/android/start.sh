#!/bin/bash
# start.sh ARGS...: (re)start the game with these arguments, one per line in sunrise-args.txt
W="${SUNSET_ANDROID:-$HOME/.cache/sunset-android}"; mkdir -p "$W"
export ANDROID_SERIAL=emulator-5580
P=io.github.juanluci.starling.dev; D=/data/data/$P/files
adb shell am force-stop $P
printf '%s\n' SUNRISE_CONTROL_PORT=47111 --control-socket $D/ctl.json "$@" > $W/args.txt
adb push $W/args.txt $D/sunrise-args.txt >/dev/null 2>&1
adb shell "touch $D/launcher-play; U=\$(stat -c %u /data/data/$P); chown \$U:\$U $D/launcher-play $D/sunrise-args.txt; restorecon -F $D/launcher-play $D/sunrise-args.txt"
rm -f $W/ctl.json; adb shell rm -f $D/ctl.json; adb logcat -c
adb shell am start -W -n $P/io.github.juanluci.starling.GameActivity >/dev/null
adb forward tcp:47111 tcp:47111 >/dev/null
