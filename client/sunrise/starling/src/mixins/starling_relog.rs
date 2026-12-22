// Auto Log's and .relog's wait before the game joins again (relog.rs).
fn sunset_starling_relog(game: &mut crate::game::ClientGame<'_>) -> std::ops::ControlFlow<Result<()>> {
    if crate::game::sunset_runtime_commands::wait_for_relog(game) {
        return std::ops::ControlFlow::Break(Ok(()));
    }
    std::ops::ControlFlow::Continue(())
}
