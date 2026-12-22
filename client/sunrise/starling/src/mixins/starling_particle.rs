// No Render: a hidden particle is not made at all (particle_add.rs); false, as the game answers for a failed one, would
// end the rest of its packet, so this answers as if it was made.
fn sunset_particle_add(options: &ParticleOptions) -> std::ops::ControlFlow<bool> {
    if ::sunset_core::lifecycle::RUNTIME.running()
        && ::sunset_core::particles::any()
        && ::sunset_core::particles::hidden(options.ty.name())
    {
        return std::ops::ControlFlow::Break(true);
    }
    std::ops::ControlFlow::Continue(())
}
