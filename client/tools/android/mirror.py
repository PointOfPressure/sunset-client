#!/usr/bin/env python3
# mirror.py SESSION: the emulator game's log and Sunset data folder, kept as files under SESSION/home for verify.py; what
# a test puts in imports (or changes in a data file) goes back to the emulator.
import io, os, subprocess, sys, tarfile, threading, time
S = sys.argv[1]
P = "io.github.juanluci.starling.dev"; D = f"/data/data/{P}/files"
DATA = f"{D}/sunrise-mods/.sunrise-mod-data/sunset"
ADB = [os.path.expanduser("~/Android/sdk/platform-tools/adb"), "-s", "emulator-5580"]
here = os.path.join(S, "home", "mods", ".horizon-mod-data", "sunset")
logs = os.path.join(S, "home", "logs")
os.makedirs(here, exist_ok=True); os.makedirs(logs, exist_ok=True)

def log():
    # tail -F loses the file when the game rotates it: ask for what is past our end, and start over on a new inode.
    path, inode, at = os.path.join(logs, "latest.log"), None, 0
    f = open(path, "wb", buffering=0)
    while True:
        try:
            out = subprocess.run([*ADB, "exec-out", f"stat -c %i {D}/logs/latest.log && tail -c +{at + 1} {D}/logs/latest.log"],
                                 stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=20).stdout
            now, _, data = out.partition(b"\n")
            if now.isdigit():
                if now != inode:
                    if inode is not None:
                        f.close(); f = open(path, "wb", buffering=0)
                    fresh = inode is not None and at
                    inode, at = now, 0
                    if fresh:
                        continue
                f.write(data); at += len(data)
        except Exception as e:  # noqa: BLE001
            print("log", e, flush=True)
        time.sleep(0.15)

seen = {}
def push():
    for root, _, files in os.walk(here):
        for name in files:
            path = os.path.join(root, name)
            try:
                at = os.stat(path).st_mtime_ns
            except OSError:
                continue
            if seen.get(path) != at:
                rel = os.path.relpath(path, here)
                to = f"{DATA}/{rel}"
                subprocess.run([*ADB, "push", path, to], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                subprocess.run([*ADB, "shell", f"chown $(stat -c %u:%g {D}) '{to}'; restorecon '{to}'"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                seen[path] = at

def pull():
    raw = subprocess.run([*ADB, "exec-out", f"cd {DATA} && tar cf - . 2>/dev/null"], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL).stdout
    if not raw:
        return
    now = set()
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        for m in t:
            path = os.path.normpath(os.path.join(here, m.name))
            if not (path + "/").startswith(here + "/"):
                continue
            if m.isdir():
                os.makedirs(path, exist_ok=True)
            elif m.isfile():
                data = t.extractfile(m).read()
                now.add(path)
                try:
                    same = open(path, "rb").read() == data
                except OSError:
                    same = False
                if not same:
                    os.makedirs(os.path.dirname(path), exist_ok=True)
                    with open(path, "wb") as f:
                        f.write(data)
                    seen[path] = os.stat(path).st_mtime_ns
    for path in list(seen):
        if path not in now:
            seen.pop(path)
            if os.path.exists(path):
                os.remove(path)

threading.Thread(target=log, daemon=True).start()
while True:
    try:
        push(); pull()
    except Exception as e:  # noqa: BLE001
        print(e, flush=True)
    time.sleep(0.25)
