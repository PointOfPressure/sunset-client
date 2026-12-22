#!/bin/bash
# put.sh OUT SMOD: put a compiled mod (starling.py's out folder) into the emulator's app
set -e
export ANDROID_SERIAL=emulator-5580
P=io.github.juanluci.starling.dev; D=/data/data/$P/files
adb shell am force-stop $P
U=$(adb shell stat -c %u /data/data/$P | tr -d '\r')
adb shell "rm -rf $D/native-libs; mkdir -p $D/native-libs $D/sunrise-native-mods; rm -f $D/sunrise-native-mods/sunset.smod"
adb push $1/. $D/native-libs/ >/dev/null 2>&1
adb push $2 $D/sunrise-native-mods/sunset.smod >/dev/null 2>&1
adb shell "chown -R $U:$U $D; chmod 755 $D/native-libs/*.so; restorecon -RF /data/data/$P"
