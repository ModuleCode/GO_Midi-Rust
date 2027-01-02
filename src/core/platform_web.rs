//! Minimal browser implementation of the desktop automation boundary.
//!
//! A WebAssembly page cannot enumerate Windows windows or inject keyboard
//! input. The UI and planner remain shared with the desktop build; actual
//! outbound input is deliberately a no-op in the browser.

use super::keymap::KeyMapping;
use super::planner::WindowTarget;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    pub hwnd: isize,
    pub title: String,
    pub process: String,
    pub pid: u32,
}

impl WindowInfo {
    pub fn to_target(&self) -> WindowTarget {
        WindowTarget {
            title: self.title.clone(),
            pid: self.pid,
            process: self.process.clone(),
            hwnd: self.hwnd,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub is_on: bool,
    pub mapping: KeyMapping,
    pub target_hwnd: isize,
}

pub struct KeyboardSimulator;

impl Default for KeyboardSimulator {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardSimulator {
    pub fn new() -> Self {
        Self
    }

    pub fn silent() -> Self {
        Self
    }

    pub fn send_key_events(&self, _events: &[KeyEvent]) {}

    pub fn release_keys(&self, _keys: &[(u16, isize)]) {}

    pub fn release_safety_modifiers(&self) {}
}

pub fn current_process_id() -> u32 {
    0
}

pub fn enumerate_windows() -> Vec<WindowInfo> {
    Vec::new()
}

pub fn is_window_valid(_hwnd: isize) -> bool {
    false
}

pub fn resolve_window_target(
    _target: &WindowTarget,
    _windows: &[WindowInfo],
) -> Option<WindowInfo> {
    None
}

pub fn is_elevated() -> bool {
    false
}

pub fn relaunch_as_admin() -> bool {
    false
}

pub fn boost_playback_thread() {}

pub fn restore_playback_thread() {}
