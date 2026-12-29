// The player as the tick's move takes it (screen_move_hook.rs): Starling's function there has no slot, so this runs in
// the call shortly before it, which every tick but a dead player's makes.
fn sunset_starling_move(game: &mut crate::game::ClientGame<'_>) {
    if !::sunset_core::lifecycle::RUNTIME.running() { return; }

    crate::game::sunset_starling_events::before_move(game);
}
