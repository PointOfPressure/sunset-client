// Reach: the block reach, plus Reach's extra (reach_hook.rs), which the client side leaves here each frame.
fn sunset_starling_reach(common: &crate::game::CommonGame) -> std::ops::ControlFlow<f64> {
    match ::sunset_core::starling::reach_extra() {
        Some(extra) if ::sunset_core::lifecycle::RUNTIME.running() => std::ops::ControlFlow::Break(common.block_reach + extra),
        _ => std::ops::ControlFlow::Continue(()),
    }
}
