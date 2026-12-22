// Keep the sun and moon. Skip the vanilla star layer only when the
// procedural pipeline has actually been installed for this world.
fn sunset_starling_stars(
    game: &crate::game::ClientGame<'_>,
    sky: &sunrise_level::environment::Sky,
    rain: f32,
) -> std::ops::ControlFlow<(Vec<Vertex>, Vec<CelestialBody>, Option<(glam::Mat4, f32)>)> {
    if sky.star_brightness > 0.0
        && ::sunset_core::lifecycle::RUNTIME.running()
        && crate::game::sunset_atmosphere_renderer::owns_sky()
    {
        // With zero brightness the nested call falls through to the game.
        let mut bodies = *sky;
        bodies.star_brightness = 0.0;
        return std::ops::ControlFlow::Break(game.celestial_geometry(&bodies, rain));
    }
    std::ops::ControlFlow::Continue(())
}
