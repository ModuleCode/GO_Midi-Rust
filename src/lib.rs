//! Shared application modules for the native and WebAssembly builds.
//!
//! The desktop binary lives in `src/main.rs`; the browser build exposes its
//! `run` entry point from this library as a `wasm-bindgen` `cdylib`.

pub mod app;
pub mod core;
pub mod theme;

#[cfg(target_family = "wasm")]
mod web;
