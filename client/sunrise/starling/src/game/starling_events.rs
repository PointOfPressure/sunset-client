// The mod API's events, for the hooks whose functions have no replacement slot in Starling (src/starling.rs): each does
// what the hook of the same name in src/mixins does on the desktop. And the menu on a phone: it is a screen of the
// game's own kind there, so the game's touch code gives it the pointer, the wheel, the keyboard and the Back key.
use super::sunset::*;
use super::sunset_compat::SunsetGame as _;
use crate::game::ClientGame;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use sunrise_client_lib::android_controls::CustomButton;
use sunrise_client_lib::input_mode::InputMode;
use sunrise_client_lib::widgets::{self, Kind};
use sunrise_gameplay_common::game::Screen;
use ::sunset_core::bridge::Ptr;
use winit::event::MouseButton;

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
            pre_tick(game);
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
            gui_key(game, key);
            return true;
        }
        let _ = screen;
        false
    }

    fn typed(&self, at: Ptr, c: char) -> bool {
        let Some(game) = game(at) else {
            return false;
        };
        if !menu_shown(game) {
            return false;
        }
        typed(game, c);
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

// A mouse press goes to the click GUI while it is open, then to the Loadouts panel and Shulker Peek's view (press.rs).
fn press(game: &mut ClientGame<'_>, button: MouseButton) -> bool {
    if menu_shown(game) {
        if !matches!(*resting(), Some((_, _, true))) {
            gui_press(game, button);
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
        gui_key(game, &key);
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

// Where a finger rests on the menu and since when, and whether it has pressed the right button (its lift is no tap then).
static RESTING: Mutex<Option<((f32, f32), Instant, bool)>> = Mutex::new(None);

fn resting() -> std::sync::MutexGuard<'static, Option<((f32, f32), Instant, bool)>> {
    RESTING.lock().unwrap_or_else(|e| e.into_inner())
}

// Each frame: a finger held still on the menu is a right click there. The game puts the pointer off the screen when the
// finger lifts, and holds no button while it only rests.
pub(crate) fn frame(game: &mut ClientGame<'_>) {
    touch_buttons(game);
    let at = game.client.cursor;
    if game.client.input_mode != InputMode::Touch || !menu_shown(game) || at.0 < 0.0 || !game.client.physical_buttons.is_empty() {
        *resting() = None;
        return;
    }
    let was = *resting();
    match was {
        Some((_, _, true)) => return,
        Some((from, since, false)) if (from.0 - at.0).hypot(from.1 - at.1) < 4.0 => {
            if since.elapsed() < LONG_PRESS {
                return;
            }
            *resting() = Some((from, since, true));
        }
        _ => {
            *resting() = Some((at, Instant::now(), false));
            return;
        }
    }
    gui_press(game, MouseButton::Right);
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
    let key = game.native_mod_key(ID, MENU_KEY, MENU_DEFAULT);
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
