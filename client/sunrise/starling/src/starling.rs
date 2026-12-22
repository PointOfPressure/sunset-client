//! The game's own external crates by the version it locks, for Sunset's game-side code: Starling's patch
//! crate depends only on what sunrise-client's manifest lists, which has none of these.
pub use {ab_glyph, naga, pollster, wgpu};
