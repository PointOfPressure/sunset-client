// Kill Aura's Silent aura (look_hook.rs): the game sends its look by the look it has, so the packets are made with the
// silent one in its place, and it gets its own back.
fn sunset_starling_look(game: &mut crate::game::ClientGame<'_>, input: u8) -> std::ops::ControlFlow<()> {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static BUSY: AtomicBool = AtomicBool::new(false);
    if !::sunset_core::lifecycle::RUNTIME.running() || BUSY.load(Relaxed) { return std::ops::ControlFlow::Continue(()); }

    let Some(own) = crate::game::sunset_starling_events::silent_look(game) else {
        return std::ops::ControlFlow::Continue(());
    };
    BUSY.store(true, Relaxed);
    game.remote_send_state(input);
    BUSY.store(false, Relaxed);
    crate::game::sunset_starling_events::own_look(game, own);
    std::ops::ControlFlow::Break(())
}
