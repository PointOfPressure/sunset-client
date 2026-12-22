// Entity Control: after the boat or the mount you drive has ticked, its move is made again with the motion Sunset
// gives it, and you sit on it where it now is.
fn sunset_starling_boat(this: &mut crate::game::ClientGame<'_>, keys: Keys) -> std::ops::ControlFlow<bool> {
    if !::sunset_core::lifecycle::RUNTIME.running() { return std::ops::ControlFlow::Continue(()); }

    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static BUSY: AtomicBool = AtomicBool::new(false);
    let boat = this.riding.is_some_and(|id| this.entities.boats.iter().any(|b| b.core.id == id));
    if BUSY.load(Relaxed) || !(boat || this.driven_mount().is_some()) {
        return std::ops::ControlFlow::Continue(());
    }
    BUSY.store(true, Relaxed);
    let value = this.remote_ride(keys);
    BUSY.store(false, Relaxed);
    if !boat {
        // The mount this client moves: from where its tick began, with its own step height.
        let Some(i) = this.driven_mount().map(|m| m.core.id).and_then(|id| this.entities.mobs.iter().position(|m| m.core.id == id)) else {
            return std::ops::ControlFlow::Break(value);
        };
        let (from, at, velocity, on_ground, step) = {
            let m = &this.entities.mobs[i];
            (m.previous, m.core.position, m.core.velocity, m.ground.on_ground, m.kind.step_height as f32)
        };
        let f = crate::game::sunset_util::facts(this, [at.x.floor() as i32, (at.y + 0.1).floor() as i32, at.z.floor() as i32]);
        let in_water = f.fluid == sunrise_client::blocks::Fluid::Water || f.waterlogged;
        // Lock yaw is the boat's: a mount already turns with its rider.
        let Some((v, _)) = super::sunset_vehicle::mount(this, velocity, on_ground, in_water) else {
            return std::ops::ControlFlow::Break(value);
        };
        let bounds = this.entities.mobs[i].bounds_at(from);
        let mut scene = sunrise_client::collisions::EntityCollisions {
            blocks: sunrise_client::collisions::SceneCollisions { world: &this.world, binding: this.collision, subject: None },
            entities: &[],
            border: None,
        };
        let moved = scene.resolve(bounds, v, step, on_ground);
        if let Ok(moved) = moved {
            let m = &mut this.entities.mobs[i];
            m.core.position = Vec3::new(from.x + moved.x, from.y + moved.y, from.z + moved.z);
            m.ground.on_ground = v.y < 0.0 && moved.y > v.y;
            let keep = |want: f64, got: f64| if (got - want).abs() > 1.0e-7 { 0.0 } else { want };
            m.core.velocity = Vec3::new(keep(v.x, moved.x), keep(v.y, moved.y), keep(v.z, moved.z));
        }
        this.position_riders();
        return std::ops::ControlFlow::Break(value);
    }
    let Some(i) = this.riding.and_then(|id| this.entities.boats.iter().position(|b| b.core.id == id)) else {
        return std::ops::ControlFlow::Break(value);
    };
    let mut b = this.entities.boats[i].clone();
    let cell = [b.core.position.x.floor() as i32, (b.core.position.y + 0.1).floor() as i32, b.core.position.z.floor() as i32];
    let f = crate::game::sunset_util::facts(this, cell);
    let in_water = f.fluid == sunrise_client::blocks::Fluid::Water || f.waterlogged;
    let Some((v, yaw)) = super::sunset_vehicle::boat(this, b.core.velocity, b.ground.on_ground, in_water) else {
        return std::ops::ControlFlow::Break(value);
    };
    if let Some(yaw) = yaw {
        b.yaw = yaw;
    }
    let obstacles = this.boat_move_obstacles(&b);
    b.core.position = b.previous;
    let mut scene = sunrise_client::collisions::EntityCollisions {
        blocks: sunrise_client::collisions::SceneCollisions { world: &this.world, binding: this.collision, subject: None },
        entities: &obstacles,
        border: None,
    };
    if let Ok(moved) = scene.resolve(b.bounds(), v, 0.0, b.ground.on_ground) {
        b.core.position = Vec3::new(b.core.position.x + moved.x, b.core.position.y + moved.y, b.core.position.z + moved.z);
        b.ground.on_ground = v.y < 0.0 && moved.y > v.y;
        let keep = |want: f64, got: f64| if (got - want).abs() > 1.0e-7 { 0.0 } else { want };
        b.core.velocity = Vec3::new(keep(v.x, moved.x), keep(v.y, moved.y), keep(v.z, moved.z));
    }
    this.entities.boats.update(i, |slot| *slot = b);
    let seat = this.player_boat_seat(i);
    if let Some(p) = this.player.as_mut() {
        p.position = seat;
    }
    std::ops::ControlFlow::Break(value)
}
