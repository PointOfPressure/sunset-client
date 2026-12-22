// Server Scan's and Anti Vanish's completion requests are answered to them, not to the chat box (vanish_completions.rs).
fn sunset_starling_completions(game: &mut crate::game::ClientGame<'_>, packet: &CommandSuggestions) -> std::ops::ControlFlow<()> {
    if !::sunset_core::lifecycle::RUNTIME.running() { return std::ops::ControlFlow::Continue(()); }

    let names = packet.suggestions.iter().map(|s| s.text.as_str());
    if crate::game::sunset_starling_events::completions(game, [packet.id, packet.start, packet.length], names) {
        return std::ops::ControlFlow::Break(());
    }
    std::ops::ControlFlow::Continue(())
}
