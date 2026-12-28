//! Shared foundations: config, telemetry, types, traits, and tests. Imports nothing else here.

pub mod clock;
pub mod config;
pub mod telemetry;
pub mod text;
pub mod traits;
pub mod types;

#[cfg(test)]
pub mod tests;
