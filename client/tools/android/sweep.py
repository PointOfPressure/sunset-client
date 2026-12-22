#!/usr/bin/env python3
# sweep.py OUT NAMES_FILE [batch]: verify.py's tests on the emulator, a batch per process; the game (or the emulator)
# is started again when it is gone. OUT gets a line per test; tests already in OUT are left out, so it can resume.
import os, re, subprocess, sys, time
A = os.path.dirname(os.path.abspath(__file__))
W = os.environ.setdefault("SUNSET_ANDROID", os.path.expanduser("~/.cache/sunset-android"))
OUT, NAMES = os.path.abspath(sys.argv[1]), [l.rstrip("\n") for l in open(sys.argv[2]) if l.strip()]
os.makedirs(W + "/shots", exist_ok=True); os.chdir(A)
BATCH = int(sys.argv[3]) if len(sys.argv) > 3 else 8
VERIFY = os.path.join(os.path.dirname(A), "verify.py")
os.environ["PATH"] = os.path.expanduser("~/Android/sdk/platform-tools") + ":" + os.environ["PATH"]
os.environ.update(ANDROID_SERIAL="emulator-5580", SUNSET_VERIFY_SESSION=W + "/session.d", SHOTS=W + "/shots")
JOIN = os.environ.get("JOIN", "")

def sh(c, t=120):
    try:
        return subprocess.run(c, shell=True, capture_output=True, text=True, timeout=t).stdout
    except subprocess.TimeoutExpired:
        return ""

def playing():
    return '"screen":"playing"' in sh("./ctl status", 30).replace(" ", "")

def note(s):
    with open(OUT, "a") as f:
        f.write(s + "\n")

def up():
    if playing():
        return
    for _ in range(3):
        if not sh("pgrep -f '[q]emu-system.*-avd starling'").strip():
            note("# emulator was gone, started again")
            sh("rm -f \"$SUNSET_ANDROID\"/avd/starling.avd/*.lock")
            subprocess.Popen(["./emu.sh"], start_new_session=True)
            sh("adb wait-for-device", 200)
            for _ in range(120):
                if sh("adb shell getprop sys.boot_completed").strip() == "1":
                    break
                time.sleep(3)
            time.sleep(10); sh("adb root"); time.sleep(4); sh("adb wait-for-device")
        sh("./start.sh " + os.environ.get("START_ARGS", ""))
        for _ in range(60):
            time.sleep(2)
            if sh("./ctl status", 20):
                break
        # A crash of the emulator can cut the world's save short: a new world each time it had to be started.
        sh(JOIN or f"./ctl open Sweep{int(time.time())} 1 creative", 120)
        time.sleep(25)
        if playing():
            return
    note("# could not get back into a world"); sys.exit(2)

def fresh():
    """Sunset's settings as a new install has them (a killed test leaves its own behind), and the tests' window size."""
    if sh("adb shell wm size").find("Override size: 1280x720") < 0:
        sh("adb shell wm size 1280x720")
    d = "/data/data/io.github.juanluci.starling.dev"
    sh(f"adb shell am force-stop io.github.juanluci.starling.dev; adb shell rm -rf {d}/files/sunrise-mods/.sunrise-mod-data/sunset")
    # The phone default steps up blocks by itself: the tests measure the game without it.
    sh(f"adb shell sed -i s/autoJump:true/autoJump:false/ {d}/files/options.txt")
    time.sleep(1)

KEEP = {"HUD", "Packet Order", "Sunset Presence", "Notifications"}
def say(s):
    sh("./ctl key t tap; ./ctl wait 2; ./ctl type '%s'; ./ctl wait 1; ./ctl key enter tap; ./ctl wait 3" % s, 60)

def clean():
    """Whatever a killed run left on goes off: the tests start from every module off."""
    sh("./ctl stop")
    log = W + "/session.d/home/logs/latest.log"
    at = os.path.getsize(log)
    say(".modules"); time.sleep(1.5)
    with open(log, errors="replace") as f:
        f.seek(at); text = f.read()
    for line in re.findall(r"\[Sunset\] \w+: (.*)", text):
        for name in line.split(", "):
            if name.endswith("*") and name[:-1] not in KEEP:
                note("# was left on: " + name[:-1]); say(".t " + name[:-1].lower())

def done():
    try:
        return {m.group(1) for m in re.finditer(r"^(?:PASS|FAIL|SKIP|LOST) (.*?) - ", open(OUT).read(), re.M)}
    except OSError:
        return set()

while True:
    have = done()
    todo = [n for n in NAMES if n not in have][:BATCH]
    if not todo:
        break
    fresh(); up(); clean()
    with open(OUT + ".raw", "a") as raw:
        p = subprocess.Popen(["python3", "-u", VERIFY, A + "/ctl", *todo], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        got = 0
        for line in p.stdout:
            raw.write(line); raw.flush()
            if re.match(r"(PASS|FAIL|SKIP) ", line):
                note(line.rstrip()); got += 1
            if "ConnectionRefused" in line or "no endpoint" in line:
                p.kill()
        p.wait()
    if not playing():
        note("# the game was gone after this batch")
        sh("adb logcat -d > \"$SUNSET_ANDROID\"/lost.%d.log" % time.time())
    if not got:
        note(f"LOST {todo[0]} - no result: the game or the run ended in it")
note("# sweep ended " + time.strftime("%H:%M"))
