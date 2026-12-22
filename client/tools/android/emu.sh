#!/bin/bash
# emu.sh [gpu mode]: the run's own emulator on port 5580, headless; ends when killed
W="${SUNSET_ANDROID:-$HOME/.cache/sunset-android}"; mkdir -p "$W"
export ANDROID_AVD_HOME="$W/avd" ANDROID_SDK_ROOT=$HOME/Android/sdk
exec ~/Android/sdk/emulator/emulator -avd starling -port 5580 -no-window -no-audio -no-boot-anim -no-snapshot -gpu ${1:-host} >"$W/emu.log" 2>&1
