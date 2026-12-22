// After a move made by the yaw the server is told (Scaffold's movement correction): the view as it was
// (screen_keys_after.rs); before_move turned the window's look, which the game copies to the player.
fn sunset_move_after(game: &mut crate::game::ClientGame<'_>) {
    if let Some(yaw) = ::sunset_core::motion::take_restore_yaw() {
        game.yaw = yaw;
        if let Some(player) = game.player.as_mut() {
            player.yaw = yaw;
        }
    }
}
