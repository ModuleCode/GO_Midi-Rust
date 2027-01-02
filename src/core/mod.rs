#[cfg(not(target_family = "wasm"))]
mod audition;
#[cfg(target_family = "wasm")]
#[path = "audition_web.rs"]
mod audition;
pub mod config;
pub mod engine;
#[cfg(not(target_family = "wasm"))]
pub mod hotkey;
#[cfg(target_family = "wasm")]
#[path = "hotkey_web.rs"]
pub mod hotkey;
pub mod keymap;
pub mod midi;
pub mod ntp;
#[cfg(not(target_family = "wasm"))]
pub mod platform;
#[cfg(target_family = "wasm")]
#[path = "platform_web.rs"]
pub mod platform;
pub mod planner;
pub mod util;
