//! Win32 平台能力：窗口枚举/恢复、键盘与鼠标模拟、管理员状态。
//!
//! 两个发送路径保持与原项目一致：
//! - 未选择目标窗口：批量 `SendInput`（发送到当前前台窗口）
//! - 已选择目标窗口：`PostMessage`（不抢占焦点，适合游戏窗口）

use std::ffi::{OsStr, OsString};
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::Path;

use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetCurrentThread, OpenProcess, QueryFullProcessImageNameW,
    SetThreadAffinityMask, SetThreadPriority, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC,
    MOUSEINPUT, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MapVirtualKeyW, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClientRect, GetForegroundWindow, GetWindowLongW,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    PostMessageW, SW_SHOWNORMAL, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WS_EX_TOOLWINDOW,
};

use super::keymap::{
    KeyMapping, MOD_ALT, MOD_CTRL, MOD_MOUSE_L, MOD_MOUSE_M, MOD_MOUSE_R, MOD_SHIFT, VK_MOUSE_L,
    VK_MOUSE_M, VK_MOUSE_R,
};
use super::planner::WindowTarget;

const MAPVK_VK_TO_VSC_VALUE: u32 = MAPVK_VK_TO_VSC;
const MK_SHIFT: usize = 0x0004;
const MK_CONTROL: usize = 0x0008;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    /// 以整数保存句柄，便于跨线程传递与放入配置；使用时转回 HWND。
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

pub fn current_process_id() -> u32 {
    unsafe { GetCurrentProcessId() }
}

fn wide_string(bytes: &[u16]) -> String {
    let end = bytes.iter().position(|unit| *unit == 0).unwrap_or(bytes.len());
    String::from_utf16_lossy(&bytes[..end])
}

fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn window_title(hwnd: HWND) -> String {
    unsafe {
        let length = GetWindowTextLengthW(hwnd);
        if length <= 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; length as usize + 1];
        let copied = GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32);
        if copied <= 0 {
            return String::new();
        }
        buffer.truncate(copied as usize);
        String::from_utf16_lossy(&buffer)
    }
}

fn process_name(pid: u32) -> String {
    if pid == 0 {
        return "Unknown".into();
    }
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return "Unknown".into();
        }
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size);
        CloseHandle(process);
        if ok == 0 || size == 0 {
            return "Unknown".into();
        }
        let path = OsString::from_wide(&buffer[..size as usize]);
        Path::new(&path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("Unknown")
            .to_owned()
    }
}

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    unsafe {
        let windows = &mut *(lparam as *mut Vec<WindowInfo>);
        if IsWindowVisible(hwnd) == 0 {
            return 1;
        }
        // 跳过不可见的工具浮窗。
        if (GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW) != 0 {
            return 1;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == GetCurrentProcessId() || pid == 0 {
            return 1;
        }
        let title = window_title(hwnd);
        if title.trim().is_empty() {
            return 1;
        }
        windows.push(WindowInfo {
            hwnd: hwnd as isize,
            title,
            process: process_name(pid),
            pid,
        });
    }
    1
}

/// 枚举当前可见、有标题、非本进程的顶层窗口，按标题排序。
pub fn enumerate_windows() -> Vec<WindowInfo> {
    let mut windows: Vec<WindowInfo> = Vec::new();
    unsafe {
        EnumWindows(
            Some(enum_window_proc),
            &mut windows as *mut Vec<WindowInfo> as LPARAM,
        );
    }
    windows.sort_by(|a, b| {
        a.title
            .to_lowercase()
            .cmp(&b.title.to_lowercase())
            .then_with(|| a.pid.cmp(&b.pid))
    });
    windows
}

pub fn is_window_valid(hwnd: isize) -> bool {
    hwnd != 0 && unsafe { IsWindow(hwnd as HWND) != 0 }
}

/// 窗口可能因游戏重启而变化。优先精确句柄，其次 PID+标题，最后用标题+进程名恢复。
pub fn resolve_window_target(target: &WindowTarget, windows: &[WindowInfo]) -> Option<WindowInfo> {
    if target.hwnd != 0 {
        if let Some(found) = windows.iter().find(|window| window.hwnd == target.hwnd) {
            return Some(found.clone());
        }
    }
    if target.pid != 0 {
        if let Some(found) = windows
            .iter()
            .find(|window| window.pid == target.pid && window.title == target.title)
        {
            return Some(found.clone());
        }
        if !target.process.is_empty() {
            if let Some(found) = windows
                .iter()
                .find(|window| window.pid == target.pid && window.process.eq_ignore_ascii_case(&target.process))
            {
                return Some(found.clone());
            }
        }
    }
    if !target.process.is_empty() {
        if let Some(found) = windows
            .iter()
            .find(|window| window.title == target.title && window.process.eq_ignore_ascii_case(&target.process))
        {
            return Some(found.clone());
        }
    }
    windows
        .iter()
        .find(|window| window.title == target.title)
        .cloned()
}

#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub is_on: bool,
    pub mapping: KeyMapping,
    /// 0 = SendInput；其它 = PostMessage 目标 HWND。
    pub target_hwnd: isize,
}

pub struct KeyboardSimulator {
    enabled: bool,
}

impl Default for KeyboardSimulator {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyboardSimulator {
    pub fn new() -> Self {
        Self {
            // 便于界面自动化验证：设置后仍完整运行引擎，但不会向系统注入按键。
            enabled: std::env::var_os("GO_MIDI_DISABLE_INPUT").is_none(),
        }
    }

    /// 单元测试专用：绝不调用 SendInput / PostMessage。
    pub fn silent() -> Self {
        Self { enabled: false }
    }

    pub fn send_key_events(&self, events: &[KeyEvent]) {
        if !self.enabled {
            return;
        }
        let mut inputs: Vec<INPUT> = Vec::with_capacity(256);
        for event in events {
            if event.target_hwnd != 0 {
                self.post_event(event);
            } else {
                self.collect_event(event, &mut inputs);
                if inputs.len() >= 240 {
                    flush_inputs(&mut inputs);
                }
            }
        }
        flush_inputs(&mut inputs);
    }

    fn post_event(&self, event: &KeyEvent) {
        let hwnd = event.target_hwnd as HWND;
        if event.is_on {
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    post_modifier(hwnd, bit, true, event.mapping.modifiers);
                }
            }
            post_primary(hwnd, event.mapping.vk, true, event.mapping.modifiers);
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    post_modifier(hwnd, bit, false, event.mapping.modifiers);
                }
            }
        } else {
            post_primary(hwnd, event.mapping.vk, false, event.mapping.modifiers);
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    post_modifier(hwnd, bit, false, event.mapping.modifiers);
                }
            }
        }
    }

    fn collect_event(&self, event: &KeyEvent, inputs: &mut Vec<INPUT>) {
        if event.is_on {
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    collect_modifier(inputs, bit, true);
                }
            }
            collect_primary(inputs, event.mapping.vk, true);
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    collect_modifier(inputs, bit, false);
                }
            }
        } else {
            collect_primary(inputs, event.mapping.vk, false);
            for bit in modifier_bits() {
                if event.mapping.modifiers & bit != 0 {
                    collect_modifier(inputs, bit, false);
                }
            }
        }
    }

    /// 释放当前追踪的主键。`keys` 为 `(vk, target_hwnd)`。
    pub fn release_keys(&self, keys: &[(u16, isize)]) {
        if !self.enabled {
            return;
        }
        let mut inputs: Vec<INPUT> = Vec::with_capacity(64);
        for (vk, target) in keys {
            if *target != 0 {
                post_primary(*target as HWND, *vk, false, 0);
            } else {
                collect_primary(&mut inputs, *vk, false);
                if inputs.len() >= 240 {
                    flush_inputs(&mut inputs);
                }
            }
        }
        flush_inputs(&mut inputs);
    }

    /// 停止/跳转/暂停后的安全兜底：额外抬起常见修饰键。
    pub fn release_safety_modifiers(&self) {
        if !self.enabled {
            return;
        }
        let mut inputs = Vec::with_capacity(4);
        for vk in [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN] {
            inputs.push(key_input(vk, true));
        }
        flush_inputs(&mut inputs);
        let _ = unsafe { GetForegroundWindow() };
    }
}

fn modifier_bits() -> [u8; 6] {
    [
        MOD_SHIFT,
        MOD_CTRL,
        MOD_ALT,
        MOD_MOUSE_L,
        MOD_MOUSE_M,
        MOD_MOUSE_R,
    ]
}

fn modifier_vk(bit: u8) -> Option<u16> {
    match bit {
        MOD_SHIFT => Some(VK_SHIFT),
        MOD_CTRL => Some(VK_CONTROL),
        MOD_ALT => Some(VK_MENU),
        _ => None,
    }
}

fn mouse_flag(bit: u8, down: bool) -> Option<u32> {
    Some(match (bit, down) {
        (MOD_MOUSE_L, true) => MOUSEEVENTF_LEFTDOWN,
        (MOD_MOUSE_L, false) => MOUSEEVENTF_LEFTUP,
        (MOD_MOUSE_M, true) => MOUSEEVENTF_MIDDLEDOWN,
        (MOD_MOUSE_M, false) => MOUSEEVENTF_MIDDLEUP,
        (MOD_MOUSE_R, true) => MOUSEEVENTF_RIGHTDOWN,
        (MOD_MOUSE_R, false) => MOUSEEVENTF_RIGHTUP,
        _ => return None,
    })
}

fn key_input(vk: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk as VIRTUAL_KEY,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { 0 },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn mouse_input(flag: u32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: 0,
                dwFlags: flag,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn flush_inputs(inputs: &mut Vec<INPUT>) {
    if inputs.is_empty() {
        return;
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        );
    }
    inputs.clear();
}

fn collect_modifier(inputs: &mut Vec<INPUT>, bit: u8, down: bool) {
    if let Some(vk) = modifier_vk(bit) {
        inputs.push(key_input(vk, !down));
    } else if let Some(flag) = mouse_flag(bit, down) {
        inputs.push(mouse_input(flag));
    }
}

fn collect_primary(inputs: &mut Vec<INPUT>, vk: u16, down: bool) {
    match vk {
        VK_MOUSE_L => inputs.push(mouse_input(if down {
            MOUSEEVENTF_LEFTDOWN
        } else {
            MOUSEEVENTF_LEFTUP
        })),
        VK_MOUSE_M => inputs.push(mouse_input(if down {
            MOUSEEVENTF_MIDDLEDOWN
        } else {
            MOUSEEVENTF_MIDDLEUP
        })),
        VK_MOUSE_R => inputs.push(mouse_input(if down {
            MOUSEEVENTF_RIGHTDOWN
        } else {
            MOUSEEVENTF_RIGHTUP
        })),
        0 => {}
        _ => inputs.push(key_input(vk, !down)),
    }
}

fn post_key(hwnd: HWND, vk: u16, up: bool) {
    unsafe {
        let scan = MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC_VALUE) & 0xFF;
        let mut lparam: isize = 1 | ((scan as isize) << 16);
        if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E) {
            lparam |= 1 << 24;
        }
        if up {
            lparam |= (1 << 30) | (1 << 31);
        }
        PostMessageW(
            hwnd,
            if up { WM_KEYUP } else { WM_KEYDOWN },
            vk as WPARAM,
            lparam,
        );
    }
}

fn post_mouse(hwnd: HWND, message: u32, modifiers: u8) {
    unsafe {
        let mut rect: RECT = zeroed();
        if GetClientRect(hwnd, &mut rect) == 0 {
            return;
        }
        let x = ((rect.right - rect.left) / 2) as u16;
        let y = ((rect.bottom - rect.top) / 2) as u16;
        let lparam = ((y as u32) << 16 | x as u32) as LPARAM;
        let mut wparam = 0usize;
        if modifiers & MOD_SHIFT != 0 {
            wparam |= MK_SHIFT;
        }
        if modifiers & MOD_CTRL != 0 {
            wparam |= MK_CONTROL;
        }
        PostMessageW(hwnd, message, wparam, lparam);
    }
}

fn post_modifier(hwnd: HWND, bit: u8, down: bool, modifiers: u8) {
    if let Some(vk) = modifier_vk(bit) {
        post_key(hwnd, vk, !down);
    } else if let Some(flag) = mouse_flag(bit, down) {
        let message = if flag == MOUSEEVENTF_LEFTDOWN || flag == MOUSEEVENTF_LEFTUP {
            if down { WM_LBUTTONDOWN } else { WM_LBUTTONUP }
        } else if flag == MOUSEEVENTF_MIDDLEDOWN || flag == MOUSEEVENTF_MIDDLEUP {
            if down { WM_MBUTTONDOWN } else { WM_MBUTTONUP }
        } else if down {
            WM_RBUTTONDOWN
        } else {
            WM_RBUTTONUP
        };
        post_mouse(hwnd, message, modifiers);
    }
}

fn post_primary(hwnd: HWND, vk: u16, down: bool, modifiers: u8) {
    match vk {
        VK_MOUSE_L => post_mouse(hwnd, if down { WM_LBUTTONDOWN } else { WM_LBUTTONUP }, modifiers),
        VK_MOUSE_M => post_mouse(hwnd, if down { WM_MBUTTONDOWN } else { WM_MBUTTONUP }, modifiers),
        VK_MOUSE_R => post_mouse(hwnd, if down { WM_RBUTTONDOWN } else { WM_RBUTTONUP }, modifiers),
        0 => {}
        _ => post_key(hwnd, vk, !down),
    }
}

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// 通过 UAC 以管理员身份重启当前可执行文件。
pub fn relaunch_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let operation = to_wide("runas");
    let file = exe.as_os_str().encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let arguments = std::env::args_os()
        .skip(1)
        .map(|arg| quote_windows_argument(&arg))
        .collect::<Vec<_>>()
        .join(" ");
    let args = to_wide(&arguments);
    let args_ptr = if arguments.is_empty() { std::ptr::null() } else { args.as_ptr() };
    unsafe {
        let result = ShellExecuteW(
            std::ptr::null_mut(),
            operation.as_ptr(),
            file.as_ptr(),
            args_ptr,
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
        result as isize > 32
    }
}

/// ShellExecuteW 的 lpParameters 需要一条完整的命令行；含空格的路径必须加引号。
fn quote_windows_argument(arg: &OsStr) -> String {
    let text = arg.to_string_lossy();
    if text.is_empty() {
        return "\"\"".into();
    }
    if !text.chars().any(|c| c.is_whitespace() || c == '"') {
        return text.into_owned();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in text.chars() {
        match ch {
            '\\' => backslashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                if backslashes > 0 {
                    out.push_str(&"\\".repeat(backslashes));
                    backslashes = 0;
                }
                out.push(ch);
            }
        }
    }
    out.push_str(&"\\".repeat(backslashes * 2));
    out.push('"');
    out
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn timeBeginPeriod(period: u32) -> u32;
    fn timeEndPeriod(period: u32) -> u32;
}

/// 提升播放线程定时精度：1ms 多媒体定时器、最高线程优先级、最后一个逻辑核心。
pub fn boost_playback_thread() {
    unsafe {
        timeBeginPeriod(1);
        let thread = GetCurrentThread();
        SetThreadPriority(thread, THREAD_PRIORITY_HIGHEST);
        let mut info: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut info);
        let processors = info.dwNumberOfProcessors as usize;
        if processors > 0 {
            let cpu = (processors - 1).min(usize::BITS as usize - 1);
            SetThreadAffinityMask(thread, 1usize << cpu);
        }
    }
}

pub fn restore_playback_thread() {
    unsafe {
        timeEndPeriod(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_enumeration_is_safe_and_sorted() {
        let windows = enumerate_windows();
        for pair in windows.windows(2) {
            assert!(pair[0].title.to_lowercase() <= pair[1].title.to_lowercase());
        }
        assert!(windows.iter().all(|window| window.pid != current_process_id()));
    }

    #[test]
    fn window_title_resolution_prefers_surviving_handle() {
        let windows = vec![
            WindowInfo { hwnd: 10, title: "A".into(), process: "a.exe".into(), pid: 1 },
            WindowInfo { hwnd: 20, title: "B".into(), process: "b.exe".into(), pid: 2 },
        ];
        let target = WindowTarget { title: "B".into(), pid: 2, process: "b.exe".into(), hwnd: 20 };
        assert_eq!(resolve_window_target(&target, &windows).unwrap().hwnd, 20);
        let mut restarted = target.clone();
        restarted.hwnd = 999;
        assert_eq!(resolve_window_target(&restarted, &windows).unwrap().hwnd, 20);
        restarted.pid = 77;
        assert_eq!(resolve_window_target(&restarted, &windows).unwrap().hwnd, 20);
    }
}
