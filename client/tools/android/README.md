# Android port: handover (paused 22 December 2026)

Branch `sunrise/starling-p8`, PR #63. Sunset runs on Starling 0.9.3 in an x86_64 Android emulator. It has never run on a
phone, and there is no arm64 build of the latest code. How the port is put together: `client/docs/sunrise.md`, "Android".
Skipped hooks and their reasons: `client/sunrise/starling/pin.toml`.

## State

- Compiles for Starling 0.9.3 on x86_64. arm64-v8a last compiled at 07b1677c08; rebuild it.
- By touch: the Sunset button opens the menu; tap, hold, scroll, sliders, binds, search and Back work; config survives a
  restart. The stick and Sneak button reach the modules (Speed, Bhop, Sneak checked).
- `verify.py` in single player: 39 pass, 17 fail, 7 skip of 475 names, stopped partway (`sp-results.txt`).
- Not run: Paper or any multiplayer, Speed's NCP/Watchdog modes, desktop Starling, a real phone.
- Ported but not seen working yet: 1.8 hand, slow swing, chat log, stars, completions, silent look, boats, relog.
- Not on Android: Client Sort, Player Activity Detector and Portals (the switch refuses and says so); New Chunks from
  liquids, Mount HUD and food overlays, No Render's menu blur, Server Scan's configuration channels (in the description).

## Next steps

1. Sort the 17 fails. Profiles, Presets, Relog and "Old profile converts" mostly read empty chat or log text. That could
   be `mirror.py` lagging behind the game's log or a real port bug: check this first. "No Fall (after other modules)"
   took 20 damage after an elytra glide. Parkour and Long Jump haven't been looked at. "No game thread found" is probably
   a check that looks for the game's process on the host.
2. Finish the single-player sweep, then Paper.
3. On-screen notes for `gui_move_incoming_boundary`, `tab_marks_local` and the font weight patches. Retest the on-screen
   keyboard after a press elsewhere, and do a full touch pass on the Dashboard style.
4. arm64-v8a build from a clean checkout, a licence check on what may be shipped (Starling is PolyForm Shield with extra
   terms, Sunset is PolyForm Strict), then a tester pack. pressure or vs. decides when testers get it.

## Set up

Linux with KVM, the Android SDK with NDK 28.2.13676358, the emulator and the `android-35` `google_apis` `x86_64` image,
Rust 1.99.1, and your own Minecraft Java Edition files. `adb` must be on `PATH`. Set `HORIZON_CTL` to a `horizon-ctl`
binary (the nightly-2026-11-20-0a875da launcher build's was used). Run-time files go to `$SUNSET_ANDROID`
(default `~/.cache/sunset-android`). `WORK` below is any build folder.

```sh
export ANDROID_HOME=~/Android/sdk RUSTUP_TOOLCHAIN=1.99.1 CARGO_TARGET_DIR=~/target-starling
python3 client/tools/starling.py WORK --abi x86_64 --smod WORK/sunset.smod
(cd WORK/source && RUSTFLAGS="-C prefer-dynamic" python3 packaging/android/build_apk.py --no-build --dev --abi x86_64)
```

- The virtual device is named `starling` and lives in `$SUNSET_ANDROID/avd`: a Pixel 7 with 720x1600 at density 320,
  8 cores, 6 GB RAM and a 6 GB data partition. Start it with `emu.sh`, then run `adb root`.
- Install `WORK/source/target/android/starling-dev-0.9.3-x86_64.apk` with `adb install -r -g`.
- Make the game's resources with Starling's `sunrise-prepare --root WORK/source --output DIR`, then push `DIR` to
  `/data/data/io.github.juanluci.starling.dev/files/resources`.
- `put.sh WORK/out WORK/sunset.smod` installs the compiled mod, `start.sh` starts the game, `ctl status` talks to it.

## Sweep

```sh
cd client/tools/android
python3 mirror.py ~/.cache/sunset-android/session.d &
python3 sweep.py sp-results.txt names.sp 8
```

It skips tests that already have a line in the results file, so delete a FAIL line to run that test again. Each batch
starts with Sunset's settings wiped. The emulator sometimes segfaults (exit 139, cause unknown); the sweep restarts it
and opens a new world.

Paper (untried): start it with `client/tools/servers.sh`, then run the sweep with a new results file and
`START_ARGS="--server 10.0.2.2:25601 --name Tester" JOIN=true SERVER=10.0.2.2:25601 WORLD=PATH_TO_PAPER_WORLD`.

These scripts were given portable paths when they were moved here from the test machine. They pass a syntax check but
haven't been run from this folder.
