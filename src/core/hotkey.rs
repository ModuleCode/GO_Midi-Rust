//! 全局 F12 热键（不拦截其它程序的 F12）。

use std::mem::zeroed;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_F12,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetMessageW, MSG, PostThreadMessageW, WM_HOTKEY, WM_QUIT,
};

const HOTKEY_ID: i32 = 0x474D;

struct Shared {
    thread_id: AtomicU32,
    registered: AtomicBool,
    error: Mutex<Option<String>>,
}

pub struct GlobalHotkey {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl GlobalHotkey {
    /// 启动独立的 Win32 消息循环并注册 F12。回调在热键线程执行，必须快速、线程安全。
    pub fn start<F>(on_toggle: F) -> Self
    where
        F: Fn() + Send + 'static,
    {
        let shared = Arc::new(Shared {
            thread_id: AtomicU32::new(0),
            registered: AtomicBool::new(false),
            error: Mutex::new(None),
        });
        let shared_for_thread = shared.clone();
        let thread = std::thread::Builder::new()
            .name("go-midi-hotkey".into())
            .spawn(move || unsafe {
                // RegisterHotKey(thread queue) 要求调用线程已有消息队列。
                let mut message: MSG = zeroed();
                let _ = windows_sys::Win32::UI::WindowsAndMessaging::PeekMessageW(
                    &mut message,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                );
                let thread_id = windows_sys::Win32::System::Threading::GetCurrentThreadId();
                shared_for_thread.thread_id.store(thread_id, Ordering::SeqCst);
                if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, MOD_NOREPEAT, VK_F12 as u32) == 0 {
                    let error = std::io::Error::last_os_error().to_string();
                    *shared_for_thread.error.lock().unwrap_or_else(|lock| lock.into_inner()) =
                        Some(error);
                } else {
                    shared_for_thread.registered.store(true, Ordering::SeqCst);
                    loop {
                        let result = GetMessageW(&mut message, std::ptr::null_mut(), 0, 0);
                        if result <= 0 {
                            break;
                        }
                        if message.message == WM_HOTKEY && message.wParam == HOTKEY_ID as usize {
                            on_toggle();
                        }
                    }
                    UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
                    shared_for_thread.registered.store(false, Ordering::SeqCst);
                }
            })
            .ok();
        Self { shared, thread }
    }

    pub fn is_registered(&self) -> bool {
        self.shared.registered.load(Ordering::SeqCst)
    }

    pub fn error(&self) -> Option<String> {
        self.shared
            .error
            .lock()
            .unwrap_or_else(|lock| lock.into_inner())
            .clone()
    }

    pub fn stop(&mut self) {
        let thread_id = self.shared.thread_id.load(Ordering::SeqCst);
        if thread_id != 0 {
            unsafe {
                PostThreadMessageW(thread_id, WM_QUIT, 0, 0);
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for GlobalHotkey {
    fn drop(&mut self) {
        self.stop();
    }
}
