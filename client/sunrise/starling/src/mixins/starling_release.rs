// Atmosphere's device objects go before the game replaces its renderer (atmosphere_release_hook.rs): on a phone also each
// time the app comes back from the background.
fn sunset_starling_release(game: &mut crate::game::ClientGame<'_>) {
    if let Some(renderer) = game.client.renderer.0.as_mut() {
        crate::game::sunset_atmosphere_renderer::release(renderer);
    }
}
