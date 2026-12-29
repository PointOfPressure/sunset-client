#!/usr/bin/env python3
"""Build Sunset for Starling (Android) the way Starling's Compile does ("Compile v2").

Fetches Starling at the commit client/sunrise/starling/pin.toml pins, applies the game patches in
client/sunrise/starling/game/, if there are any, unless the tree already has them (once upstream
merges them, they are skipped), stages the game as Starling's store base does, generates the package with
`sunrise.py --target starling` and compiles it with the game's `tools/android_native_sdk.py mods`.
The staged game is reused while the pin and the patches are unchanged.
"""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tomllib

CLIENT = Path(__file__).resolve().parents[1]
PORT = CLIENT / "sunrise" / "starling"


def run(command, cwd=None, env=None, log=None):
    print("+", " ".join(str(part) for part in command), flush=True)
    if log:
        with open(log, "a", encoding="utf-8") as out:
            done = subprocess.run(command, cwd=cwd, env=env, stdout=out, stderr=subprocess.STDOUT)
        if done.returncode:
            sys.exit(f"failed ({done.returncode}), see {log}")
        return ""
    return subprocess.run(command, cwd=cwd, env=env, check=True, text=True,
                          stdout=subprocess.PIPE).stdout


def git(tree, *args, check=True):
    return subprocess.run(["git", "-C", str(tree), *args], text=True, capture_output=True, check=check)


def patches():
    return sorted((PORT / "game").glob("*.patch"))


def fetch(pin, source, mirror):
    """A fresh checkout of the pinned commit with the game patches applied."""
    if source.exists():
        shutil.rmtree(source)
    origin = str(mirror) if mirror else pin["repository"]
    run(["git", "clone", "-q", "--no-checkout", *(["--shared"] if mirror else ["--filter=blob:none"]),
         origin, str(source)])
    if git(source, "cat-file", "-e", pin["starling"] + "^{commit}", check=False).returncode:
        run(["git", "-C", str(source), "fetch", "-q", "origin", pin["starling"]])
    run(["git", "-C", str(source), "checkout", "-q", "--detach", pin["starling"]])
    for patch in patches():
        if git(source, "apply", "--reverse", "--check", str(patch), check=False).returncode == 0:
            print(f"starling: {patch.name} is already in the tree, skipped")
            continue
        # Starling's stage takes the committed tree (HEAD), so each patch becomes a commit.
        run(["git", "-C", str(source), "-c", "user.name=Sunset build", "-c", "user.email=sunset@localhost",
             "-c", "commit.gpgsign=false", "am", "-q", "--keep-cr", str(patch)])
        print(f"starling: applied {patch.name}")


def stage(source, logs, env):
    """Starling's store base (mod-builds scripts/store_base.sh), without its pre-build cache."""
    staging = source.parent / "staging"
    if staging.exists():
        shutil.rmtree(staging)
    with open(logs / "stage.log", "w", encoding="utf-8") as err:
        staged = subprocess.run([sys.executable, "tools/prebuilt_game.py", "stage", str(staging), "--widen"],
                                cwd=source, env=env, text=True, stdout=subprocess.PIPE, stderr=err)
    if staged.returncode:
        sys.exit(f"stage failed, see {logs / 'stage.log'}")
    staged_dir = staged.stdout.strip().splitlines()[-1]
    run(["rsync", "-a", "--delete", "--exclude", ".git", "--exclude", "target", staged_dir + "/", "./"], cwd=source)
    if (source / "tools/android_widen.py").is_file():
        run([sys.executable, "tools/android_widen.py", "."], cwd=source, env=env, log=logs / "widen.log")
    (staging / "stage-in").rename(source / ".unstaged")
    shutil.rmtree(staging)
    home = source / ".android-patch-home"
    tool_env = {**env, "CARGO_TARGET_DIR": "target/host-tools", "SUNRISE_ANDROID_PATCH_HOME": str(home)}
    run(["cargo", "build", "-q", "--release", "-p", "sunrise-native-build", "--bin", "sunrise-android-patch"],
        cwd=source, env=tool_env, log=logs / "patchtool.log")
    run(["target/host-tools/release/sunrise-android-patch", "--tool"], cwd=source, env=tool_env,
        log=logs / "patchtool.log")
    run([sys.executable, "tools/android_native_sdk.py", "prepare"], cwd=source, env=env, log=logs / "prepare.log")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("work", type=Path, help="work folder: the Starling tree, logs and the compiled mod")
    parser.add_argument("--mirror", type=Path, help="a local Starling clone to fetch from instead of GitHub")
    parser.add_argument("--abi", default="x86_64", choices=("x86_64", "arm64-v8a"))
    parser.add_argument("--profile", default="quick")
    parser.add_argument("--stage-only", action="store_true", help="stop after staging the game")
    parser.add_argument("--smod", type=Path, help="compile this package instead of generating one")
    args = parser.parse_args()

    pin = tomllib.loads((PORT / "pin.toml").read_text(encoding="utf-8"))
    work = args.work.absolute()
    source, logs = work / "source", work / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    home = Path.home()
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(RUSTUP_TOOLCHAIN=pin["rust"], PATH=f"{home}/.cargo/bin:{env['PATH']}")
    env.setdefault("ANDROID_HOME", str(home / "Android/sdk"))
    env.setdefault("ANDROID_NDK_HOME", str(Path(env["ANDROID_HOME"]) / "ndk" / pin["ndk"]))
    target = {"x86_64": "x86_64-linux-android", "arm64-v8a": "aarch64-linux-android"}[args.abi]
    run(["rustup", "component", "add", "rust-src", "--toolchain", pin["rust"]], env=env, log=logs / "rustup.log")
    run(["rustup", "target", "add", target, "--toolchain", pin["rust"]], env=env, log=logs / "rustup.log")

    digest = hashlib.sha256(pin["starling"].encode())
    for patch in patches():
        digest.update(patch.read_bytes())
    stamp = source / ".sunset-staged"
    if not stamp.is_file() or stamp.read_text() != digest.hexdigest():
        fetch(pin, source, args.mirror)
        stage(source, logs, env)
        stamp.write_text(digest.hexdigest())
    if args.stage_only:
        return

    smod = work / "sunset.smod"
    if smod.exists():
        smod.unlink()
    if args.smod:
        shutil.copyfile(args.smod, smod)
    else:
        run([sys.executable, str(CLIENT / "tools/sunrise.py"), str(smod), "--target", "starling"], env=env)
    out = work / "out"
    if out.exists():
        shutil.rmtree(out)
    # The staged game is the pinned commit plus the game patches: its own HEAD.
    commit = git(source, "rev-parse", "HEAD").stdout.strip()
    mod_env = {**env, "SUNRISE_GAME_BUILD_ID": commit, "HORIZON_GAME_BUILD_ID": commit,
               "RUSTFLAGS": "-C prefer-dynamic", "SUNRISE_UNSTAGED_SOURCE": str(source / ".unstaged"),
               "SUNRISE_ANDROID_PATCH": str(source / "target/host-tools/release/sunrise-android-patch"),
               "SUNRISE_ANDROID_PATCH_HOME": str(source / ".android-patch-home")}
    if shared := env.get("CARGO_TARGET_DIR"):
        # The SDK takes the libraries from the tree's own target folder.
        built = Path(shared).absolute() / target / args.profile
        link = source / "target" / target / args.profile
        built.mkdir(parents=True, exist_ok=True)
        link.parent.mkdir(parents=True, exist_ok=True)
        if link.is_symlink():
            link.unlink()
        if not link.exists():
            link.symlink_to(built)
    (logs / "mods.log").unlink(missing_ok=True)
    run([sys.executable, "tools/android_native_sdk.py", "mods", str(out), str(smod), "--profile", args.profile,
         "--abi", args.abi], cwd=source, env=mod_env, log=logs / "mods.log")
    print(f"starling: compiled into {out}")


if __name__ == "__main__":
    main()
