// The clicks waiting for the next input tick. Starling keeps them on the vanilla mappings, for a server and a local
// world alike, and counts them: Sunset's own are told from the player's exactly, and taken back alone.
use crate::game::ClientGame;

const SLOTS: [&str; 3] = ["key.attack", "key.use", "key.pickItem"];

/// Clicks waiting for attack, use and pick.
pub fn counts(game: &ClientGame<'_>) -> [u32; 3] {
    SLOTS.map(|name| game.pending_mapping_clicks(name))
}

pub fn pending_buttons(game: &ClientGame<'_>) -> [bool; 2] {
    let [attack, using, _] = counts(game);
    [attack > 0, using > 0]
}

/// Takes back `owned` clicks of each.
pub fn cancel(game: &mut ClientGame<'_>, owned: [u32; 3]) {
    for (name, n) in SLOTS.into_iter().zip(owned) {
        for _ in 0..n {
            if !game.consume_mapping_click(name) {
                break;
            }
        }
    }
}

/// One more click on attack or use.
pub fn click(game: &mut ClientGame<'_>, attack: bool) {
    game.client.vanilla_mappings.toggle_state_mut(if attack { 2 } else { 3 }).click();
}
