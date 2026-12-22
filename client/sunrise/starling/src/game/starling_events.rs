// The mod API's events, for the hooks whose functions have no replacement slot in Starling (src/starling.rs): each does
// what the hook of the same name in src/mixins does on the desktop. And the menu on a phone: it is a screen of the
// game's own kind there, so the game's touch code gives it the pointer, the wheel, the keyboard and the Back key.
use super::sunset::*;
use super::sunset_compat::SunsetGame as _;
use crate::game::ClientGame;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sunrise_client_lib::android_controls::CustomButton;
use sunrise_client_lib::input_mode::InputMode;
use sunrise_client_lib::widgets::{self, Kind};
use sunrise_gameplay_common::game::Screen;
use ::sunset_core::bridge::Ptr;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

// The window's game, by its address: an event from any other host is not answered.
static GAME: AtomicUsize = AtomicUsize::new(0);

struct Events;

pub(crate) fn register(game: &ClientGame<'_>) {
    GAME.store(std::ptr::from_ref(game).addr(), Ordering::Relaxed);
    ::sunset_core::starling::EVENTS.set(&Events);
}

fn known(game: Ptr) -> bool {
    game.addr() == GAME.load(Ordering::Relaxed)
}

fn game<'a>(game: Ptr) -> Option<&'a mut ClientGame<'a>> {
    // SAFETY: the pointer is the `&mut dyn ClientHost` the event lends for the call, and at the address of the window's
    // ClientGame (the host the game raises its client events with), so it is that game; it is used during the call only.
    known(game).then(|| unsafe { &mut *game.cast::<ClientGame<'a>>() })
}

fn game_ref<'a>(game: Ptr) -> Option<&'a ClientGame<'a>> {
    // SAFETY: as above, from a `&dyn ClientHost`, and only read.
    known(game).then(|| unsafe { &*game.cast_const().cast::<ClientGame<'a>>() })
}

fn winit_button(button: i32) -> Option<MouseButton> {
    Some(match button {
        0 => MouseButton::Left,
        1 => MouseButton::Right,
        2 => MouseButton::Middle,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        _ => return None,
    })
}

impl ::sunset_core::starling::Events for Events {
    fn tick(&self, at: Ptr) {
        if let Some(game) = game(at) {
            super::sunset_sky::shown(game);
            slow_swing(game);
            touch_keys(game);
            pre_tick(game);
            JUMP.with(|jump| jump.set(jump_parts(game)));
            module_keys(game);
        }
    }

    fn mouse(&self, at: Ptr, button: i32, pressed: bool) -> bool {
        let (Some(game), Some(button)) = (game(at), winit_button(button)) else {
            return false;
        };
        if pressed && press(game, button) {
            return true;
        }
        if game.native_playing() {
            super::sunset_parity::clicked(game, button == MouseButton::Left && pressed);
            key(game, &sunrise_client_lib::keybinds::mouse_name(button), pressed);
        }
        false
    }

    fn key(&self, at: Ptr, screen: &str, key: &str) -> bool {
        let Some(game) = game(at) else {
            return false;
        };
        if menu_shown(game) {
            menu_key(game, key);
            if let Some(c) = key_char(key) {
                keyed().push((c, Instant::now()));
            }
            return true;
        }
        let _ = screen;
        false
    }

    // A touch button's key: the game does not send it through the function the key hook is on (mixins/key.rs), and only
    // raises this event. A keyboard's has been there already.
    fn input_key(&self, at: Ptr, key: &str) {
        let Some(game) = game(at) else {
            return;
        };
        let Some(code) = sunrise_client_lib::keybinds::key_code(key) else {
            return;
        };
        if !game.client.mobile.custom_keys.contains(&code) || !game.native_playing() {
            return;
        }
        held().push(code);
        super::sunset::key(game, key, true);
    }

    fn typed(&self, at: Ptr, c: char) -> bool {
        let Some(game) = game(at) else {
            return false;
        };
        if !menu_shown(game) {
            return false;
        }
        match take_keyed(c) {
            None => typed(game, c),
            // The key went in as the small letter.
            Some(key) if key != c => with(|s| {
                if let Some(Editor { draft: Ok(draft), .. }) = s.gui.editor.as_mut() {
                    draft.key(super::sunset_text_edit::EditKey::Backspace);
                    draft.insert(&c.to_string());
                }
            }),
            Some(_) => {}
        }
        true
    }

    fn wheel(&self, at: Ptr, steps: f32) -> bool {
        let Some(game) = game(at) else {
            return false;
        };
        if !menu_shown(game) {
            return false;
        }
        gui_wheel(game, steps);
        true
    }

    fn pick(&self, at: Ptr, event: &mut mod_api::ClientPickEvent<'_>) {
        if let Some(game) = game(at) {
            pick(game, event);
        }
    }

    // The game's jump_power (living_motion.rs): the player's attribute and the block underfoot, then Jump Boost.
    fn jump_power(&self, scale: f64) -> Option<f64> {
        JUMP.with(std::cell::Cell::get).map(|[strength, boost]| strength * scale + boost).filter(|p| p.is_finite() && *p > 0.0)
    }

    fn frame(&self, at: Ptr) {
        if let Some(game) = game(at) {
            super::sunset_sky::shown(game);
            chat_lines(game);
        }
    }

    fn hides_layer(&self, layer: &str) -> bool {
        layer == "minecraft:crosshair" && super::sunset_crosshair_flags::queue()
    }

    fn zoom(&self, at: Ptr) -> Option<f32> {
        super::sunset_render::zoom_now(game_ref(at)?)
    }

    fn turn(&self, at: Ptr, by: [f64; 2]) -> [f64; 2] {
        let Some(game) = game_ref(at) else {
            return by;
        };
        let scale = super::sunset_render::zoom_turn(game).unwrap_or(1.0);
        let [x, y] = by.map(|v| v * scale);
        if super::sunset_render::turn(game, x, y) { [0.0; 2] } else { [x, y] }
    }
}

// The characters of the keys the menu has had, until each comes by itself: a keyboard sends both, the on-screen one
// often the character alone.
static KEYED: Mutex<Vec<(char, Instant)>> = Mutex::new(Vec::new());

fn keyed() -> std::sync::MutexGuard<'static, Vec<(char, Instant)>> {
    KEYED.lock().unwrap_or_else(|e| e.into_inner())
}

fn take_keyed(c: char) -> Option<char> {
    let mut keyed = keyed();
    keyed.retain(|(_, at)| at.elapsed() < Duration::from_millis(250));
    let i = keyed.iter().position(|(k, _)| k.eq_ignore_ascii_case(&c))?;
    Some(keyed.remove(i).0)
}

// What the liquid_pick, wall_hit and reach hooks do to the crosshair: a mob in Hit Through Walls' reach is before the
// block, a block in Reach's is hit, and else the water or lava Liquid Interact wants.
fn pick(game: &mut ClientGame<'_>, event: &mut mod_api::ClientPickEvent<'_>) {
    use mod_api::CrosshairTarget;
    use sunrise_gameplay_common::game::{GameGameExt1 as _, pick_ray::PickRayGameExt1 as _};
    if let (Some(CrosshairTarget::Block { .. }), Some(CrosshairTarget::Entity { entity, point })) = (&*event.result, &event.entity_candidate) {
        let distance = (0..3).map(|i| (point[i] - event.origin[i]).powi(2)).sum::<f64>().sqrt();
        if super::sunset_player::hit_through_walls(game, distance, entity.id() as u32) {
            *event.result = event.entity_candidate.clone();
        }
    }
    if event.result.is_some() {
        return;
    }
    let far = super::sunset_player::reach_extra().and_then(|_| {
        let (eye, dir) = game.aim()?;
        game.clip_ray(eye, dir, game.reach())
    });
    let hit = far.or_else(|| super::sunset_parity::liquid_pick(game).flatten());
    if let Some(target) = hit.and_then(|hit| game.crosshair_block_target(hit)) {
        *event.result = Some(target);
    }
}

thread_local! {
    // This tick's jump: the speed up that the attribute gives, and what Jump Boost adds.
    static JUMP: std::cell::Cell<Option<[f64; 2]>> = const { std::cell::Cell::new(None) };
}

// The movement keys: Sunset reads and writes the held keys, Starling moves by its key mappings and the touch stick.
const MOVE_KEYS: [KeyCode; 7] =
    [KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD, KeyCode::Space, KeyCode::ShiftLeft, KeyCode::ControlLeft];
// A bit for each of them: held here for a touch button or the stick, and let go of by a module while still pressed.
static TOUCH_HELD: AtomicUsize = AtomicUsize::new(0);
static LET_GO: AtomicUsize = AtomicUsize::new(0);

// What the player presses, by the mappings (keys, touch buttons, the toggles) and the stick's eight directions.
fn pressed(game: &ClientGame<'_>) -> usize {
    use sunrise_client::keybinds::VanillaMappingSlot;
    if game.client.screen != Screen::Playing {
        return 0;
    }
    let mut bits = 0;
    for (i, key) in MOVE_KEYS.iter().enumerate() {
        if VanillaMappingSlot::by_default_key(*key).is_some_and(|slot| game.client.vanilla_mappings.is_down(slot)) {
            bits |= 1 << i;
        }
    }
    if let Some([left, forward]) = game.touch_move_stick() {
        // The sine of 22.5 degrees: a stick between two directions presses both.
        let part = left.hypot(forward) * 0.383;
        if part > 0.0 {
            for (i, along) in [forward, -forward, left, -left].into_iter().enumerate() {
                bits |= usize::from(along > part) << i;
            }
        }
    }
    bits
}

// Before the modules: a touch button and the stick hold their keys as a keyboard does.
fn touch_keys(game: &mut ClientGame<'_>) {
    use sunrise_client_lib::held::Source;
    let (down, let_go) = (pressed(game), LET_GO.load(Ordering::Relaxed));
    let mut held = TOUCH_HELD.load(Ordering::Relaxed);
    for (i, key) in MOVE_KEYS.iter().enumerate() {
        let bit = 1 << i;
        if down & bit != 0 && let_go & bit == 0 && !game.client.keys.raw(key) {
            game.client.keys.press(*key, Source::Pad);
            held |= bit;
        } else if down & bit == 0 && held & bit != 0 {
            game.client.keys.release(key, Source::Pad);
            held &= !bit;
        }
    }
    TOUCH_HELD.store(held, Ordering::Relaxed);
}

// After them: the keys they pressed or let go of go into the tick's move (starling.rs movement).
fn module_keys(game: &ClientGame<'_>) {
    let down = pressed(game);
    let (mut on, mut off) = (0, 0);
    if game.client.screen == Screen::Playing {
        for (i, key) in MOVE_KEYS.iter().enumerate() {
            let bit = 1 << i;
            match (game.client.keys.raw(key), down & bit != 0) {
                // A key the player holds that is mapped to something else is not a module's.
                (true, false) if !game.client.physical_keys.contains(key) => on |= bit,
                (false, true) => off |= bit,
                _ => {}
            }
        }
    }
    LET_GO.store(off, Ordering::Relaxed);
    ::sunset_core::starling::set_module_keys(on as u8, off as u8);
}

fn jump_parts(game: &ClientGame<'_>) -> Option<[f64; 2]> {
    use sunrise_gameplay_common::game::tables::WorldTablesExt as _;
    let p = game.player.as_ref()?;
    let at = |down: f64| [p.position.x.floor() as i32, (p.position.y - down).floor() as i32, p.position.z.floor() as i32];
    // Honey is the one block with a jump factor (0.5): the block at the feet first, else the one that carries him.
    let honey = [at(0.0), at(0.500_001)].iter().any(|&b| &*game.block_name(b) == "minecraft:honey_block");
    let boost = game.potions.effects.amplifier("jump_boost").map_or(0.0, |a| 0.1 * f64::from(a + 1));
    Some([p.attribute("minecraft:jump_strength").ok()? * if honey { 0.5 } else { 1.0 }, boost])
}

// Hand View's Slow swing (swing_hand.rs): a swing that just started lasts longer.
fn slow_swing(game: &mut ClientGame<'_>) {
    use super::sunset_hand_view::{SLOW_SWING, SLOW_SWING_TICKS};
    if SLOW_SWING.load(Ordering::Relaxed)
        && let Some(swing) = game.swing.current.as_mut()
    {
        swing.duration_ticks = swing.duration_ticks.max(SLOW_SWING_TICKS);
    }
}

// Each line new in the chat, for Debug Report's log and plugins (debug_chat_hook.rs).
fn chat_lines(game: &ClientGame<'_>) {
    static SEEN: AtomicU64 = AtomicU64::new(0);
    let chat = &game.client.chat_ui.chat;
    let received = chat.received;
    let new = received.saturating_sub(SEEN.swap(received, Ordering::Relaxed)) as usize;
    for line in chat.messages.iter().take(new).rev() {
        ::sunset_core::chat_log::added(&line.content.strip_legacy().plain(), line.source as u8);
    }
}

// Modules that do nothing on Android, for the hooks Starling has no place for (the list and the reasons are in
// client/sunrise/starling/pin.toml): their switch says so.
pub(super) fn missing(name: &str) -> bool {
    matches!(name, "Client Sort" | "Player Activity Detector" | "Portals")
}

// What a module's own description leaves out here.
pub(super) fn about(name: &str) -> Option<&'static str> {
    Some(match name {
        "Client Sort" => "Not available on Android.",
        "Player Activity Detector" => "Finds chunks players keep loaded. Not available on Android.",
        "Portals" => "Keeps menus open in nether portals. Not available on Android.",
        "New Chunks" => "Shows new and old chunks. On Android by flowing liquids only, not by palettes.",
        "HUD" => "On-screen info. Mount HUD and the food overlays are not available on Android.",
        "No Render" => "Hides fog and overlays. The blur behind menus stays on Android.",
        "Server Scan" => "Shows what the server reports about itself. On Android without the channels it names while joining.",
        _ => return None,
    })
}

// A mouse press goes to the click GUI while it is open, then to the Loadouts panel and Shulker Peek's view (press.rs).
fn press(game: &mut ClientGame<'_>, button: MouseButton) -> bool {
    if menu_shown(game) {
        if !matches!(*resting(), Some((_, _, Finger::Pressed))) {
            gui_press(game, button);
            keyboard_away(game);
        }
        return true;
    }
    super::sunset_loadouts::press(game, button == MouseButton::Right)
        || super::sunset_render::peek_press(game, button == MouseButton::Middle)
}

// A character for the menu: a bind being chosen takes its key, the text editor and the search take the character. The
// on-screen keyboard sends characters without keys.
fn typed(game: &mut ClientGame<'_>, c: char) {
    let key = match c {
        ' ' => Some("key.keyboard.space".to_owned()),
        c if c.is_ascii_alphanumeric() => Some(format!("key.keyboard.{}", c.to_ascii_lowercase())),
        _ => None,
    };
    if with(|s| s.gui.editor.is_some()) {
        with(|s| {
            if let Some(Editor { draft: Ok(draft), .. }) = s.gui.editor.as_mut() {
                draft.insert(&c.to_string());
            }
        });
    } else if let Some(key) = key {
        menu_key(game, &key);
    }
}

// A key for the menu. Once a bind has its key, the keyboard its row brought up goes again: what is typed next would
// go to the search.
fn menu_key(game: &mut ClientGame<'_>, key: &str) {
    let binding = with(|s| s.binding.is_some());
    gui_key(game, key);
    if binding && with(|s| s.binding.is_none()) && touch() {
        game.client.touch.wanted = false;
        game.android_keyboard(false);
    }
}

// The keys touch buttons hold down for Sunset. Their release is read each frame: the game raises no event for one that
// lifts while a screen is open.
static HELD: Mutex<Vec<KeyCode>> = Mutex::new(Vec::new());

fn held() -> std::sync::MutexGuard<'static, Vec<KeyCode>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

fn release_keys(game: &mut ClientGame<'_>) {
    let down = &game.client.mobile.custom_keys;
    let up: Vec<KeyCode> = held().extract_if(.., |k| !down.contains(k)).collect();
    for name in up.into_iter().filter_map(sunrise_client_lib::keybinds::key_name) {
        super::sunset::key(game, name, false);
    }
}

// Whether the player last used a finger, for the menu's hints.
static TOUCH: AtomicBool = AtomicBool::new(false);

pub(crate) fn touch() -> bool {
    TOUCH.load(Ordering::Relaxed)
}

// The menu's hints for a finger (gui_hint).
pub(super) fn hint(binding: bool, menu_open: bool, searching: bool) -> &'static str {
    if binding {
        "Press a key on the keyboard   Back: cancel"
    } else if menu_open {
        "Tap a row to choose it   Back: close"
    } else if searching {
        "Tap: on or off   Hold: settings   Back: clear the search"
    } else {
        "Tap: on or off   Hold: settings   Back: close"
    }
}

// The menu is open and its screen is the one shown (the world's own while it is still opening).
pub(crate) fn menu_shown(game: &ClientGame<'_>) -> bool {
    gui_open() && game.mod_screen() == Some(ID)
}

pub(crate) fn open_screen(game: &mut ClientGame<'_>) -> bool {
    game.mod_screen_open(ID)
}

pub(crate) fn close_screen(game: &mut ClientGame<'_>) {
    game.mod_screen_close(ID);
}

// How long a finger rests on the menu to press the right button (a module's settings, a bind cleared).
const LONG_PRESS: Duration = Duration::from_millis(450);
// And for this many frames: where one takes that long by itself, a tap would count as a long press.
const LONG_FRAMES: usize = 4;
static FRAMES: AtomicUsize = AtomicUsize::new(0);

// What a finger on the menu has done so far.
#[derive(Clone, Copy, PartialEq)]
enum Finger {
    Rests,
    // It pressed the right button: its lift is no tap then.
    Pressed,
    // It scrolls or drags: resting later is no long press.
    Moved,
}

// A finger on the menu: where it landed, since when, and what it did.
static RESTING: Mutex<Option<((f32, f32), Instant, Finger)>> = Mutex::new(None);
// The pointer with no finger on it. The game puts it off the screen for one frame when a finger lifts, and then back
// where that was; None is that one frame.
static LEFT_AT: Mutex<Option<(f32, f32)>> = Mutex::new(None);

fn resting() -> std::sync::MutexGuard<'static, Option<((f32, f32), Instant, Finger)>> {
    RESTING.lock().unwrap_or_else(|e| e.into_inner())
}

// Each frame: a finger held still on the menu is a right click there (the game itself only makes a left click of a
// tap, when it lifts).
pub(crate) fn frame(game: &mut ClientGame<'_>) {
    TOUCH.store(game.client.input_mode == InputMode::Touch, Ordering::Relaxed);
    ::sunset_core::starling::set_reach_extra(super::sunset_player::reach_extra());
    release_keys(game);
    touch_buttons(game);
    if long_press(game) {
        gui_press(game, MouseButton::Right);
        keyboard_away(game);
    }
}

// A press beside what is typed in puts the on-screen keyboard away, as on the game's screens.
fn keyboard_away(game: &mut ClientGame<'_>) {
    let at = gui_cursor(game);
    let typing = with(|s| {
        s.binding.is_some() || s.gui.editor.is_some() || super::sunset_dashboard::on() && inside(super::sunset_dashboard::search_rect(s), at)
            || !super::sunset_dashboard::on() && inside(search_field(s.gui.view_w), at)
    });
    if touch() && !typing {
        game.client.touch.wanted = false;
        game.android_keyboard(false);
    }
}

fn long_press(game: &ClientGame<'_>) -> bool {
    let at = game.client.cursor;
    let mut left_at = LEFT_AT.lock().unwrap_or_else(|e| e.into_inner());
    let mut resting = resting();
    if !touch() || !menu_shown(game) {
        *resting = None;
        *left_at = Some(at);
        return false;
    }
    if at.0 < 0.0 {
        *resting = None;
        *left_at = None;
        return false;
    }
    let Some((from, since, finger)) = resting.as_mut() else {
        if *left_at.get_or_insert(at) != at {
            FRAMES.store(0, Ordering::Relaxed);
            *resting = Some((at, Instant::now(), Finger::Rests));
        }
        return false;
    };
    if *finger != Finger::Rests {
        return false;
    }
    if (from.0 - at.0).hypot(from.1 - at.1) >= 4.0 || !game.client.physical_buttons.is_empty() {
        *finger = Finger::Moved;
        return false;
    }
    let frames = FRAMES.fetch_add(1, Ordering::Relaxed);
    if since.elapsed() < LONG_PRESS || frames < LONG_FRAMES {
        return false;
    }
    *finger = Finger::Pressed;
    true
}

// The answer to a completion request, for whichever of Sunset's own asked it: they read the packet's bytes.
pub(crate) fn completions<'s>(game: &mut ClientGame<'_>, head: [i32; 3], names: impl Iterator<Item = &'s str>) -> bool {
    fn varint(out: &mut Vec<u8>, value: usize) {
        let mut v = value as u32;
        while v >= 0x80 {
            out.push(v as u8 | 0x80);
            v >>= 7;
        }
        out.push(v as u8);
    }
    let mut data = Vec::new();
    for v in head {
        varint(&mut data, v as usize);
    }
    let names: Vec<&str> = names.collect();
    varint(&mut data, names.len());
    for name in names {
        varint(&mut data, name.len());
        data.extend_from_slice(name.as_bytes());
        // No tooltip.
        data.push(0);
    }
    super::sunset_server_scan::completions(&data) || super::sunset_vanish::completions(game, &data)
}

// The player's own look, while a silent one stands in for it.
pub(crate) struct OwnLook {
    look: (f32, f32),
    aim: Option<[f32; 2]>,
    steer: Option<f32>,
}

// Puts the silent look in place of the one about to be sent: None when that goes as it is.
pub(crate) fn silent_look(game: &mut ClientGame<'_>) -> Option<OwnLook> {
    let steer = game.client.remote.as_ref()?.starling.steer_yaw;
    let (yaw, pitch) = game.interaction_rotation();
    let look = (steer.unwrap_or(yaw), pitch);
    let sent = super::sunset_rotation::sent(look);
    if sent == look {
        return None;
    }
    let own = OwnLook { look: (game.yaw, game.pitch), aim: game.client.mobile.touch_aim.take(), steer };
    (game.yaw, game.pitch) = sent;
    if let Some(remote) = game.client.remote.as_mut() {
        remote.starling.steer_yaw = None;
    }
    Some(own)
}

pub(crate) fn own_look(game: &mut ClientGame<'_>, own: OwnLook) {
    (game.yaw, game.pitch) = own.look;
    game.client.mobile.touch_aim = own.aim;
    if let Some(remote) = game.client.remote.as_mut() {
        remote.starling.steer_yaw = own.steer;
    }
}

// The open menu's sliders and text fields as the game's own focus targets, so a finger drags the first sideways and
// brings up the keyboard on the second. In the HUD's pixels.
pub(super) fn targets(s: &State) {
    let scale = gui_scale();
    let on_screen = |r: [f32; 4]| r.map(|v| v * scale);
    if s.gui.editor.is_some() {
        widgets::target_as(on_screen(editor_rect(s.gui.view_w, s.gui.view_h)), Kind::Field);
        return;
    }
    let search = if super::sunset_dashboard::on() { super::sunset_dashboard::search_rect(s) } else { search_field(s.gui.view_w) };
    widgets::target_as(on_screen(search), Kind::Field);
    for (r, hit) in gui_rows(s) {
        match hit {
            Hit::Setting(i, j) => {
                if let Value::Num { .. } = s.modules[i].settings[j].value {
                    // Its lower part: the number above it is tapped to type it.
                    let top = number_band(r).min(r[1] + r[3] * 0.5);
                    let track = [r[0], r[2]].map(|v| v * scale);
                    widgets::target_as(on_screen([r[0], top, r[2], r[1] + r[3] - top]), Kind::Slider { value: 0.0, track });
                }
            }
            Hit::Bind(_) => widgets::target_as(on_screen(r), Kind::Field),
            _ => {}
        }
    }
}

const MENU_LABEL: &str = "Sunset";
// Kept in Sunset's own settings once the button was made: a player who deletes it keeps it deleted.
const MADE: &str = "touch_button";

// A phone has no Right Shift: the first time the touch controls show, one of Starling's own custom buttons is made for
// the menu key. It is the player's from then on (moved, sized or deleted in the touch controls' editor), and follows
// the menu key when that changes.
fn touch_buttons(game: &mut ClientGame<'_>) {
    if game.client.input_mode != InputMode::Touch || !game.native_playing() || game.player.is_none() || !game.native_on(ID) {
        return;
    }
    static CHECKED: AtomicUsize = AtomicUsize::new(0);
    // Once a second is often enough for a key that changes in a menu.
    if !CHECKED.fetch_add(1, Ordering::Relaxed).is_multiple_of(60) {
        return;
    }
    // Not a Shift or Control: the game's touch buttons make those Sneak and Sprint, and tell no mod.
    let usable = |k: &String| !k.ends_with(".shift") && !k.ends_with(".control");
    let first = game.native_mod_key(ID, MENU_KEY, MENU_DEFAULT);
    let second = game.native_mod_key(ID, MENU2_KEY, MENU2_DEFAULT);
    let Some(key) = [first, second].into_iter().map(|k| k.to_string()).find(usable) else {
        return;
    };
    let made = game.native_setting(ID, MADE).is_some();
    let buttons = &mut game.client.mobile.controls.settings.custom_buttons;
    match buttons.iter_mut().find(|b| b.custom_label == MENU_LABEL) {
        Some(button) if button.key == key => return,
        Some(button) => button.key = key,
        None if made => return,
        None => {
            let mut button = CustomButton::new(key, 0);
            button.custom_label = MENU_LABEL.to_owned();
            for place in &mut button.layouts {
                place.center = [0.93, 0.27];
            }
            buttons.push(button);
        }
    }
    if let Err(e) = game.client.mobile.controls.settings.save() {
        log::warn!("Sunset: the touch controls were not saved: {e}");
    }
    game.client.settings.touch = game.client.mobile.controls.settings.clone();
    game.native_set_setting(ID, MADE, "1");
}

// What the movement event left for the tick's move: a stopped sprint, a hit's slowdown, the yaw the move is made by.
pub(crate) fn before_move(game: &mut ClientGame<'_>) {
    use ::sunset_core::motion;
    let Some(pending) = motion::take_pending_move() else {
        return;
    };
    let hits = motion::take_attack_slow().min(5);
    if game.client.screen == Screen::Dead || game.sleeping.is_some() || game.riding.is_some() {
        return;
    }
    if (game.using.is_some() || pending.block_scale.is_some()) && motion::no_slow_grim() {
        motion::set_across(None);
        motion::set_up(None);
    }
    let yaw = game.yaw;
    let Some(player) = game.player.as_mut() else {
        return;
    };
    if hits > 0 {
        let cut = 0.6f64.powi(hits as i32);
        player.velocity.x *= cut;
        player.velocity.z *= cut;
    }
    if hits > 0 || pending.no_sprint || pending.freeze {
        let _ = player.set_sprinting(false);
    }
    if let Some(turn) = pending.turn {
        motion::set_restore_yaw(Some(yaw));
        game.yaw = turn;
    }
}
