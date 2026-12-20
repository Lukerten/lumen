//! Shared filesystem primitives for Lumen tools.

mod paths;
mod write;

pub use paths::{config_home, config_home_from, home_from};
pub use write::write_atomic;
