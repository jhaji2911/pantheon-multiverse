//! cosmos: the deterministic physics of Pantheon's universes.
//!
//! Integer-only, counter-randomised, order-free: a universe's history is a pure function
//! of its seed and laws, so any device can compute any part of it and get the same world.

pub mod arena;
pub mod cosmology;
pub mod laws;
pub mod multiverse;
pub mod rng;
pub mod universe;
pub mod vm;

pub use laws::{Laws, Op};
pub use multiverse::{Config, Multiverse};
pub use universe::{Status, Universe};
