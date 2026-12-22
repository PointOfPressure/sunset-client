//! What only the Starling build has below the game: the game's own external crates by the version it locks, for Sunset's
//! game-side code (Starling's patch crate depends only on what sunrise-client's manifest lists, which has none of
//! these), and the way from the mod API's events to that code.
//!
//! Many of the functions Sunset hooks on the desktop have no replacement slot in Starling, but the game raises an event
//! of its mod API at the same place. `Sunset` (lib.rs) hears those and hands each to the game-side `Events`
//! (src/game/starling_events.rs), with the event's host as an untyped pointer as in bridge.rs: the host is the game.
pub use {ab_glyph, naga, pollster, wgpu};

use crate::bridge::{Hook, Ptr};
use mod_api::ClientHost;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};

pub trait Events: Sync {
    /// Before a client tick.
    fn tick(&self, game: Ptr);
    /// A mouse button (GLFW's number) went down or up, before any screen has it; true takes it.
    fn mouse(&self, game: Ptr, button: i32, pressed: bool) -> bool;
    /// A key went down in the screen with this id; true takes it.
    fn key(&self, game: Ptr, screen: &str, key: &str) -> bool;
    /// A character typed in a screen; true takes it.
    fn typed(&self, game: Ptr, c: char) -> bool;
    /// The wheel (or a finger's scroll) over a screen, in steps; true takes it.
    fn wheel(&self, game: Ptr, steps: f32) -> bool;
    /// A key went down after the game had it, from wherever it came.
    fn input_key(&self, game: Ptr, key: &str);
    /// The game picked what the crosshair is on: Reach, Liquid Interact and Hit Through Walls pick again.
    fn pick(&self, game: Ptr, event: &mut mod_api::ClientPickEvent<'_>);
    /// The speed up of a jump at this scale of the player's own jump strength (legacy_jump_hook.rs).
    fn jump_power(&self, scale: f64) -> Option<f64>;
    /// Before a frame is drawn, after its packets and ticks.
    fn frame(&self, game: Ptr);
    /// Whether this layer of the game's HUD is left out.
    fn hides_layer(&self, layer: &str) -> bool;
    /// The view's zoom: what divides the field of view.
    fn zoom(&self, game: Ptr) -> Option<f32>;
    /// The view is about to turn by `by` (the mouse, a finger, a pad): the zoom slows it, and a free camera takes it.
    fn turn(&self, game: Ptr, by: [f64; 2]) -> [f64; 2];
}

// Reach's extra blocks (f64 bits; u64::MAX: off), for the reach hook, which only sees what both sides of the game share.
static REACH_EXTRA: AtomicU64 = AtomicU64::new(u64::MAX);

pub fn reach_extra() -> Option<f64> {
    let bits = REACH_EXTRA.load(Ordering::Relaxed);
    (bits != u64::MAX).then(|| f64::from_bits(bits))
}

pub fn set_reach_extra(extra: Option<f64>) {
    REACH_EXTRA.store(extra.map_or(u64::MAX, f64::to_bits), Ordering::Relaxed);
}

pub static EVENTS: Hook<&'static dyn Events> = Hook::new();

/// The game-side code, once registered and while Sunset runs.
pub fn events() -> Option<&'static dyn Events> {
    EVENTS.get().filter(|_| crate::lifecycle::RUNTIME.running())
}

/// The event's host as the pointer the game-side code turns back into the game.
pub fn game(host: &mut dyn ClientHost) -> Ptr {
    std::ptr::from_mut(host).cast()
}

/// The same for an event that only lends the game: the game-side code only reads through it.
pub fn game_ref(host: &dyn ClientHost) -> Ptr {
    std::ptr::from_ref(host).cast_mut().cast()
}

// The movement keys (W S A D, jump, sneak, sprint: a bit each) modules hold down or keep up: Starling moves by its key
// mappings, which a module's writes to the held keys don't reach.
static KEYS_ON: AtomicU8 = AtomicU8::new(0);
static KEYS_OFF: AtomicU8 = AtomicU8::new(0);

pub fn set_module_keys(on: u8, off: u8) {
    KEYS_ON.store(on, Ordering::Relaxed);
    KEYS_OFF.store(off, Ordering::Relaxed);
}

/// The keys the player moves with this tick, as the screen_keys hook changes them on the desktop: GUI Move's keys,
/// a slower or frozen move, no sprint. What the tick's move takes further waits in `motion::set_pending_move`.
pub fn movement(input: &mut mod_api::MovementInput) {
    use crate::motion;
    let block_scale = motion::take_block_use_scale();
    let keys = &mut input.key_presses;
    let (on, off) = (KEYS_ON.load(Ordering::Relaxed), KEYS_OFF.load(Ordering::Relaxed));
    for (bit, key) in
        [&mut keys.forward, &mut keys.backward, &mut keys.left, &mut keys.right, &mut keys.jump, &mut keys.sneak, &mut keys.sprint]
            .into_iter()
            .enumerate()
    {
        *key = (*key || on & 1 << bit != 0) && off & 1 << bit == 0;
    }
    if (on | off) & 0b1111 != 0 {
        input.move_vector = keyboard(keys.forward, keys.backward, keys.left, keys.right);
    }
    let screen = motion::screen_keys(motion::Keys {
        forward: keys.forward,
        backward: keys.backward,
        left: keys.left,
        right: keys.right,
        jump: keys.jump,
        shift: keys.sneak,
        sprint: keys.sprint,
        analog: Some(input.move_vector),
    });
    let turn = motion::take_move_yaw();
    let no_sprint = motion::take_no_sprint() || block_scale.is_some_and(|s| s < 1.0);
    let freeze = motion::take_freeze();
    let scale = match (motion::take_input_scale(), block_scale) {
        (Some(a), Some(b)) => Some(a * b),
        (a, b) => a.or(b),
    };
    motion::set_pending_move(Some(motion::PendingMove { block_scale, turn, no_sprint, freeze }));
    if let Some(k) = screen {
        (keys.forward, keys.backward, keys.left, keys.right) = (k.forward, k.backward, k.left, k.right);
        (keys.jump, keys.sneak, keys.sprint) = (k.jump, k.shift, k.sprint);
        input.move_vector = k.analog.unwrap_or_else(|| keyboard(k.forward, k.backward, k.left, k.right));
    }
    if let Some(scale) = scale {
        input.move_vector = input.move_vector.map(|v| v * scale);
    }
    if freeze {
        *input = mod_api::MovementInput::default();
        motion::set_across(None);
        motion::set_up(None);
        motion::set_strafe_dir(None);
        motion::set_flying_speed(None);
    }
    if no_sprint || freeze {
        input.key_presses.sprint = false;
    }
}

/// The game's move vector for held keys: left and forward, no longer than one.
fn keyboard(forward: bool, backward: bool, left: bool, right: bool) -> [f32; 2] {
    let axis = |a: bool, b: bool| f32::from(i8::from(a) - i8::from(b));
    let (x, y) = (axis(left, right), axis(forward, backward));
    let length = x.hypot(y).max(1.0);
    [x / length, y / length]
}
