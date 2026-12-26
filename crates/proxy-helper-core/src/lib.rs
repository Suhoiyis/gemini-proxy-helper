//! Core library for Google AI Proxy Helper v2.0.0.
//!
//! Zero GUI / Tauri dependencies; shared by both the pure GUI shell (`src-tauri`)
//! and the pure console CLI companion (`crates/proxy-helper-cli`).

pub mod cli;
pub mod config;
pub mod models;
pub mod ops;
pub mod platform;
pub mod probe;
pub mod profile;
pub mod proxy;
pub mod status;
pub mod strings;
