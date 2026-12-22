// The chat's suggestions for . commands (chat_suggest.rs): a click on its list picks one.
fn sunset_chat_suggest_click(game: &mut crate::game::ClientGame<'_>) -> std::ops::ControlFlow<bool> {
    if ::sunset_core::lifecycle::RUNTIME.running() && crate::game::sunset_chat_suggest::click(game) {
        return std::ops::ControlFlow::Break(true);
    }
    std::ops::ControlFlow::Continue(())
}
