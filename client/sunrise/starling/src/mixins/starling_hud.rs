// The HUD (hud.rs), at the start of the game's own overlay layer: Starling keeps no corners for mods to share, so
// Sunset's are its own, clear of the effect icons as the game's are.
fn sunset_hud(game: &mut crate::game::ClientGame<'_>, batch: &mut sunrise_client_lib::hud::HudBatch) {
    if !::sunset_core::lifecycle::RUNTIME.running() { return; }

    let mut corners = sunrise_client_lib::extras_hud::Corners::new(batch.width, batch.height, game.effect_rows_height());
    crate::game::sunset::hud(game, batch, &mut corners);
}
