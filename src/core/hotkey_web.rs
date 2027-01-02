//! Web placeholder for the Windows global F12 hotkey.

pub struct GlobalHotkey;

impl GlobalHotkey {
    pub fn start<F>(_on_toggle: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        Self
    }

    pub fn is_registered(&self) -> bool {
        false
    }

    pub fn error(&self) -> Option<String> {
        Some("Web 版不支持全局 F12 热键".to_string())
    }

    pub fn stop(&mut self) {}
}

impl Drop for GlobalHotkey {
    fn drop(&mut self) {
        self.stop();
    }
}
