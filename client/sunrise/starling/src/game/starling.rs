// Sunset's Starling adapter. Starling split the game: what the desktop nightly's Game did itself is now in extension
// traits over CommonGame, and part of its state is in ClientGame::client. The prelude brings those traits into every
// Sunset module (the generator adds the line), and Adapter gives back the calls Starling renamed or dropped, each doing
// what the nightly's did.
use crate::game::ClientGame;
use sunrise_client_lib::extras::Corner;
use sunrise_client_lib::held::Source;
use sunrise_client_lib::keymapping::KeyState;
use sunrise_core::geometry::Vec3;
use sunrise_core::position::BlockPos;
use sunrise_gameplay_common::game::Hit;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;
// Starling's generated crate root re-exports sunrise_theme, but gets the dependency only when a module names it.
use sunrise_theme::FONT as _;

/// A corner as Sunset's settings name it.
pub(crate) fn corner_label(corner: Corner) -> &'static str {
    match corner {
        Corner::TopLeft => "Top left",
        Corner::TopRight => "Top right",
        Corner::BottomLeft => "Bottom left",
        Corner::BottomRight => "Bottom right",
    }
}

pub(crate) mod prelude {
    pub(crate) use super::Adapter as _;
    pub(crate) use sunrise_gameplay_common::game::native_hooks::base::BaseGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::side_ops::events::EventsSideGameExt as _;
    pub(crate) use sunrise_gameplay_common::game::GameGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::collision_source::CollisionSourceGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::game_mode_common::GameModeCommonGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::held_items::HeldItemsGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::integrated_common::IntegratedCommonGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::pick_ray::PickRayGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::scoreboard_common::CommonGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::side_ops::presentation::PresentationSideGameExt as _;
    pub(crate) use sunrise_gameplay_common::game::spear::SpearGameExt1 as _;
    pub(crate) use sunrise_gameplay_common::game::tables::{GameItems as _, WorldTablesExt as _};
}
use prelude::*;

/// What `super::{...}` named in the nightly's game module.
pub(crate) mod scope {
    pub(crate) use crate::game::client_side::agent::*;
    pub(crate) use crate::game::*;
    pub(crate) use sunrise_gameplay_common::game::{Dim, Screen, minecarts};
}

/// The player as the nightly's native hooks gave it.
pub(crate) struct NativePlayer {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub dimension: &'static str,
}

/// Puts a mapping back as it was. Its clicks stay as they are now: the nightly queued them apart from the state.
pub(crate) fn restore(state: &mut KeyState, saved: KeyState) {
    let clicks = state.pending_clicks();
    *state = saved;
    while state.consume_click() {}
    for _ in 0..clicks {
        state.click();
    }
}

// Baritone's hold of attack or use (and Scaffold's and Auto Totem's taking them for a tick). The nightly kept it in `left` and `right`, apart from the vanilla mapping a device
// or a toggle holds; Starling has the mapping alone. HELD is that mapping without Baritone's hold: native presses reach
// it too while the hold lasts, and letting go puts it back, so a player's press takes over and a screen never
// remembers the hold.
static HELD: std::sync::Mutex<[Option<KeyState>; 2]> = std::sync::Mutex::new([None, None]);
thread_local! { static HOLDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

fn held() -> std::sync::MutexGuard<'static, [Option<KeyState>; 2]> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// Presses attack (0) or use (1) and holds it.
pub(crate) fn hold(game: &mut ClientGame<'_>, i: usize) {
    held()[i].get_or_insert_with(|| game.client.vanilla_mappings.toggle_state(i + 2).clone());
    let options = [game.client.settings.toggle_attack, game.client.settings.toggle_use];
    game.client.settings.toggle_attack = false;
    game.client.settings.toggle_use = false;
    let nested = HOLDING.with(|flag| flag.replace(true));
    let _ = game.mouse_mapping([MouseButton::Left, MouseButton::Right][i], true, Source::Agent);
    HOLDING.with(|flag| flag.set(nested));
    [game.client.settings.toggle_attack, game.client.settings.toggle_use] = options;
}

/// Lets go of it: the mapping is what the player left it. With nothing kept a screen has let go of it already.
pub(crate) fn let_go(game: &mut ClientGame<'_>, i: usize) {
    if let Some(saved) = held()[i].take() {
        restore(game.client.vanilla_mappings.toggle_state_mut(i + 2), saved);
    }
}

/// Takes the button from the player until `let_go`, which gives it back if they still hold it (or hold it by then).
pub(crate) fn suspend(game: &mut ClientGame<'_>, i: usize) {
    let state = game.client.vanilla_mappings.toggle_state_mut(i + 2);
    held()[i].get_or_insert_with(|| state.clone());
    state.is_down = false;
}

/// Whether the player holds attack (0) or use (1), with any device or toggle: Baritone's hold is not theirs.
pub(crate) fn natively_down(game: &ClientGame<'_>, i: usize) -> bool {
    held()[i].as_ref().map_or_else(|| game.client.vanilla_mappings.toggle_state(i + 2).is_down, |state| state.is_down)
}

/// Leaves it as it is: another task holds the button now.
pub(crate) fn leave(i: usize) {
    held()[i] = None;
}

/// A press or release of attack or use from outside Baritone, heard before the game acts on it.
pub(crate) fn native_button(i: usize, pressed: bool, toggles: bool) {
    if !HOLDING.with(std::cell::Cell::get)
        && let Some(saved) = held()[i].as_mut()
    {
        saved.set_down(pressed, toggles);
    }
}

/// A screen opened or closed: the game let go of every mapping, so nothing is left to put back.
pub(crate) fn screen_changed() {
    *held() = [None, None];
}

/// The block the next use acts on in place of the crosshair's (Scaffold's own click), and the target it covers.
struct Forced {
    hit: Hit,
    covered: Option<Option<mod_api::CrosshairTarget>>,
}
static FORCED: std::sync::Mutex<Option<Forced>> = std::sync::Mutex::new(None);

fn forced() -> std::sync::MutexGuard<'static, Option<Forced>> {
    FORCED.lock().unwrap_or_else(|e| e.into_inner())
}

/// Full light in every world.
struct White;

impl sunrise_client_lib::custom_lightmap::Lightmaps for White {
    fn is_empty(&self) -> bool {
        false
    }
    fn has(&self, _: i32) -> bool {
        true
    }
    fn pixels(
        &self,
        _: i32,
        _: &sunrise_client_lib::custom_lightmap::Input,
    ) -> Option<sunrise_client_lib::custom_lightmap::Pixels> {
        Some([255; 16 * 16 * 4])
    }
}

pub(crate) trait Adapter {
    fn attack_down(&self) -> bool;
    fn use_down(&self) -> bool;
    fn set_attack_down(&mut self, down: bool);
    fn set_use_down(&mut self, down: bool);
    fn pad_holds(&self, mapping: &str) -> bool;
    fn native_data_dir(&self, mod_id: &str) -> std::path::PathBuf;
    fn native_player(&self) -> Option<NativePlayer>;
    fn frames_per_second(&self) -> u32;
    fn native_corner_shown(&self, corner: Corner) -> bool;
    fn local_attack_clicks(&self) -> i32;
    fn clear_local_attack_clicks(&mut self);
    fn toggles_button(&self, button: usize) -> bool;
    fn dragon_distance(&self, eye: [f64; 3], dir: [f64; 3], reach: f64) -> Option<f64>;
    fn set_fullbright(&mut self, on: bool);
    fn close_container(&mut self);
    fn mob_team(&self, id: u32) -> Option<&sunrise_client_lib::scoreboard::Team>;
    fn play_at_feet(&mut self, sound: &str);
    fn redirectable_hit(&self) -> Option<(usize, f64)>;
    fn anchor_works(&self) -> bool;
    fn clip_collider(&self, from: Vec3, to: Vec3) -> Option<Vec3>;
    fn forced_hit(&self) -> Option<Hit>;
    fn force_hit(&mut self, hit: Option<Hit>) -> Option<Hit>;
    fn use_forced_hit(&mut self);
}

impl Adapter for ClientGame<'_> {
    /// The nightly's `left`: attack is held, by a device, a toggle or Sunset.
    fn attack_down(&self) -> bool {
        self.client.vanilla_mappings.toggle_state(2).is_down
    }
    /// The nightly's `right`.
    fn use_down(&self) -> bool {
        self.client.vanilla_mappings.toggle_state(3).is_down
    }
    fn set_attack_down(&mut self, down: bool) {
        self.client.vanilla_mappings.toggle_state_mut(2).is_down = down;
    }
    fn set_use_down(&mut self, down: bool) {
        self.client.vanilla_mappings.toggle_state_mut(3).is_down = down;
    }

    /// The attack clicks waiting in a local world. The nightly queued a server's apart, where these callers never saw them.
    fn local_attack_clicks(&self) -> i32 {
        if self.client.remote.is_some() { 0 } else { self.client.vanilla_mappings.toggle_state(2).pending_clicks() }
    }
    fn clear_local_attack_clicks(&mut self) {
        if self.client.remote.is_none() {
            while self.client.vanilla_mappings.toggle_state_mut(2).consume_click() {}
        }
    }

    /// Whether attack (0) or use (1) toggles when pressed. A finger's never does.
    fn toggles_button(&self, button: usize) -> bool {
        self.client.input_mode != sunrise_client_lib::input_mode::InputMode::Touch && self.toggle_options()[button + 2]
    }

    /// How far along the view the nearest part of a living dragon is, within `reach`.
    fn dragon_distance(&self, eye: [f64; 3], dir: [f64; 3], reach: f64) -> Option<f64> {
        let dragon = self.entities.dragon.as_ref().filter(|d| d.alive() && d.id != 0)?;
        (0..8)
            .filter_map(|i| sunrise_gameplay_common::game::ray_box(eye, dir, reach, dragon.part_box(i)))
            .min_by(f64::total_cmp)
    }

    /// Whether a controller or a touch button holds the key mapping named `mapping` (`key.jump`): both reach the held
    /// keys as the pad. Attack and use keep no source on Starling; their mapping's own state is what a device left.
    fn pad_holds(&self, mapping: &str) -> bool {
        let key = match mapping {
            "key.forward" => KeyCode::KeyW,
            "key.back" => KeyCode::KeyS,
            "key.left" => KeyCode::KeyA,
            "key.right" => KeyCode::KeyD,
            "key.jump" => KeyCode::Space,
            "key.sneak" => KeyCode::ShiftLeft,
            "key.sprint" => KeyCode::ControlLeft,
            _ => return false,
        };
        self.client.keys.held_by(&key, Source::Pad)
    }

    /// A native mod's own folder. Not created here.
    fn native_data_dir(&self, mod_id: &str) -> std::path::PathBuf {
        sunrise_gameplay_common::game::native_hooks::mod_data_root().join(mod_id)
    }

    fn native_player(&self) -> Option<NativePlayer> {
        let p = self.player.as_ref()?;
        Some(NativePlayer {
            x: p.position.x,
            y: p.position.y,
            z: p.position.z,
            yaw: self.yaw,
            pitch: self.pitch,
            dimension: self.dim.id(),
        })
    }

    /// The frames of the last second.
    fn frames_per_second(&self) -> u32 {
        self.client.fps.round().max(0.0) as u32
    }

    /// Whether a box in `corner` shows: F3 takes both top corners, and a bottom one while a chart is drawn there.
    fn native_corner_shown(&self, corner: Corner) -> bool {
        let charts = &self.client.debug_charts;
        !(self.client.debug
            && match corner {
                Corner::TopLeft | Corner::TopRight => true,
                Corner::BottomLeft => charts.fps || charts.network && !self.has_singleplayer_server(),
                Corner::BottomRight => charts.fps && !charts.tick_times.is_empty() || charts.network || charts.lightmap,
            })
    }

    /// The nightly's renderer flag kept the light texture white. Here a custom lightmap of ours does; a resource pack
    /// that draws the texture with its own shader reads the brightness option instead, so that goes past full.
    fn set_fullbright(&mut self, on: bool) {
        static SET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let was = SET.swap(on, std::sync::atomic::Ordering::Relaxed);
        if !on && !was {
            return;
        }
        let (gamma, pack) = (self.client.settings.gamma as f32, self.client.client_pack.custom_lightmap.clone());
        if let Some(renderer) = self.client.renderer.0.as_mut() {
            renderer.gamma = if on { 100.0 } else { gamma };
            renderer.set_custom_lightmap(if on { std::sync::Arc::new(White) } else { pack });
        }
    }

    fn close_container(&mut self) {
        self.close_container_client();
    }

    /// The team of a mob or another player: its own, else its root owner's when it is a tamed pet.
    fn mob_team(&self, id: u32) -> Option<&sunrise_client_lib::scoreboard::Team> {
        match self.entities.mobs.iter().find(|m| m.core.id == id) {
            Some(mob) => self.mob_team_of(mob),
            None => self.entity_team(id),
        }
    }

    fn play_at_feet(&mut self, sound: &str) {
        self.client_play_at_feet(sound);
    }

    /// The redirectable projectile under the crosshair within the attack reach, and how far along the view it is.
    fn redirectable_hit(&self) -> Option<(usize, f64)> {
        let (id, distance) = match self.cached_entity_pick() {
            Some(hit) => hit.map(|(entity, distance, _)| (entity.id(), distance))?,
            None => self.pick_entity_hit_unified().map(|hit| (hit.id, hit.distance_sq.sqrt()))?,
        };
        let index = self.entities.projectiles.iter().position(|p| p.core.id == id)?;
        Some((index, distance))
    }

    fn anchor_works(&self) -> bool {
        self.dimension_type().respawn_anchor_works
    }

    /// Where the segment first meets a block's collision shape, if it does (tall grass lets a stab through).
    fn clip_collider(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let mut scene = sunrise_client_lib::collisions::SceneCollisions {
            world: &self.world,
            binding: self.collision,
            subject: None,
        };
        sunrise_core::geometry::traverse_blocks(from, to, 512, |p: BlockPos| {
            let state = self.world.block(p.x, p.y, p.z);
            if self.res.facts().is_air(state) {
                return None;
            }
            let shape = self.collision.collision_shape(&mut scene, state, [p.x, p.y, p.z]).ok()?;
            shape.clip(from, to, p).map(|hit| hit.location)
        })
        .ok()
        .flatten()
    }

    fn forced_hit(&self) -> Option<Hit> {
        forced().as_ref().map(|f| f.hit)
    }

    /// The nightly's `forced_hit = hit`: until it is taken back, a use acts on `hit`. Gives the one before it.
    fn force_hit(&mut self, hit: Option<Hit>) -> Option<Hit> {
        let before = forced().take();
        match before.as_ref().map(|f| f.covered) {
            Some(Some(target)) => self.publish_client_pick(target),
            Some(None) => self.client.tick_hit.set(None),
            None => {}
        }
        if let Some(hit) = hit {
            *forced() = Some(Forced { hit, covered: None });
            self.use_forced_hit();
        }
        before.map(|f| f.hit)
    }

    /// Starling picks once a tick and stores it, over a hit forced before that pick: the use hook puts it back. A mob
    /// under the crosshair still takes the click first, as it did over the nightly's forced hit.
    fn use_forced_hit(&mut self) {
        let Some(hit) = forced().as_ref().map(|f| f.hit) else { return };
        if !self.uses_stored_pick() {
            self.client.tick_hit.set(Some(Some(hit)));
            return;
        }
        let stored = self.stored_client_pick();
        if matches!(stored, Some(mod_api::CrosshairTarget::Entity { .. })) {
            return;
        }
        let Some(target) = self.crosshair_block_target(hit) else { return };
        if let Some(f) = forced().as_mut()
            && (f.covered.is_none() || stored != Some(target))
        {
            f.covered = Some(stored);
        }
        self.publish_client_pick(Some(target));
    }
}
