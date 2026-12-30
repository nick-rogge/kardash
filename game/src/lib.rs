//! The game itself: rules, one world, and the factory running in it. It knows
//! nothing about networks or databases, so the server and the preview share it.
pub mod factory;
pub mod rules;
pub mod world;
pub use rules::Rules;
pub use world::{Ask, Mode, Out, World};

/// The world moves forward this many times a second.
pub const TICKS_PER_SECOND: u64 = 20;
