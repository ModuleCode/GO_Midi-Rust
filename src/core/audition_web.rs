//! Web placeholder for the Windows built-in MIDI audition output.
//!
//! Browsers do not expose the WinMM MIDI output used by the desktop build.
//! Playback state still works, but audition mode reports a clear error instead
//! of attempting Windows calls.

pub(crate) struct MidiOutput;

impl MidiOutput {
    pub(crate) fn open() -> Result<Self, String> {
        Err("Web 版暂不支持 Windows MIDI 合成器试听".to_string())
    }

    pub(crate) fn send(&self, _message: u32) -> bool {
        false
    }

    pub(crate) fn reset(&self) {}
}
