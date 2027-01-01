//! Windows 内置 MIDI 合成器（Microsoft GS Wavetable Synth）的试听输出。

use windows_sys::Win32::Media::Audio::{
    HMIDIOUT, midiOutClose, midiOutGetErrorTextW, midiOutGetNumDevs, midiOutOpen, midiOutReset,
    midiOutShortMsg,
};

/// 一个已打开的 Windows MIDI 输出设备。只能在创建它的音频工作线程中使用。
pub(crate) struct MidiOutput {
    handle: HMIDIOUT,
}

impl MidiOutput {
    pub(crate) fn open() -> Result<Self, String> {
        let device_count = unsafe { midiOutGetNumDevs() };
        if device_count == 0 {
            return Err(
                "未检测到 Windows MIDI 输出设备，请在系统声音设置中启用 Microsoft GS Wavetable Synth 后重试"
                    .to_string(),
            );
        }
        let mut handle: HMIDIOUT = std::ptr::null_mut();
        // MIDI_MAPPER (-1) 选择系统默认的 MIDI 输出设备。
        let result = unsafe { midiOutOpen(&mut handle, u32::MAX, 0, 0, 0) };
        if result != 0 {
            return Err(format!(
                "无法打开 Windows MIDI 输出设备：{}",
                error_text(result)
            ));
        }
        Ok(Self { handle })
    }

    pub(crate) fn send(&self, message: u32) -> bool {
        unsafe { midiOutShortMsg(self.handle, message) == 0 }
    }

    /// 立刻停止由本输出设备发出的所有音符（暂停、停止、跳转、切换模式时使用）。
    pub(crate) fn reset(&self) {
        unsafe {
            midiOutReset(self.handle);
        }
    }
}

impl Drop for MidiOutput {
    fn drop(&mut self) {
        self.reset();
        unsafe {
            midiOutClose(self.handle);
        }
    }
}

fn error_text(code: u32) -> String {
    let mut buffer = [0u16; 256];
    let result =
        unsafe { midiOutGetErrorTextW(code, buffer.as_mut_ptr(), buffer.len() as u32) };
    if result == 0 {
        let length = buffer
            .iter()
            .position(|character| *character == 0)
            .unwrap_or(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..length]);
        if !text.trim().is_empty() {
            return format!("{text}（WinMM 错误码 {code}）");
        }
    }
    format!("WinMM 错误码 {code}")
}
