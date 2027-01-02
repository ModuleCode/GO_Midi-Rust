//! Native Windows audio-to-MIDI transcription.
//!
//! Audio is decoded and resampled on the calling worker thread, then the same
//! Spotify Basic Pitch model used by the Web build runs locally through
//! `basic-pitch-rs` and its pure-Rust tract backend. No audio leaves the PC.

use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use basic_pitch::model::{Backend, TractBackend};
use basic_pitch::{BasicPitch, Posteriorgrams};
use basic_pitch_cli::audio::load;
use basic_pitch_cli::resample::Resampler;

use super::NativeAiEvent;

const MAX_AUDIO_SECONDS: f64 = 600.0;

struct ProgressBackend {
    inner: TractBackend,
    sender: Sender<NativeAiEvent>,
    total_windows: usize,
    completed_windows: AtomicUsize,
}

impl ProgressBackend {
    fn new(sender: Sender<NativeAiEvent>, total_windows: usize) -> basic_pitch::Result<Self> {
        Ok(Self {
            inner: TractBackend::new()?,
            sender,
            total_windows: total_windows.max(1),
            completed_windows: AtomicUsize::new(0),
        })
    }
}

impl Backend for ProgressBackend {
    fn predict_window(&self, window: &[f32]) -> basic_pitch::Result<Posteriorgrams> {
        let output = self.inner.predict_window(window)?;
        let done = self.completed_windows.fetch_add(1, Ordering::Relaxed) + 1;
        let fraction = done as f32 / self.total_windows as f32;
        let _ = self.sender.send(NativeAiEvent::Progress {
            stage: "正在识别音符…".to_string(),
            progress: 0.10 + fraction.min(1.0) * 0.85,
        });
        Ok(output)
    }
}

fn report(sender: &Sender<NativeAiEvent>, stage: &str, progress: f32) {
    let _ = sender.send(NativeAiEvent::Progress {
        stage: stage.to_string(),
        progress: progress.clamp(0.0, 1.0),
    });
}

/// Decode, transcribe, and send the resulting Standard MIDI File on `sender`.
pub(crate) fn transcribe_file(path: &Path, midi_name: String, sender: Sender<NativeAiEvent>) {
    if let Err(message) = run(path, &midi_name, &sender) {
        let _ = sender.send(NativeAiEvent::Failed { message });
    }
}

fn run(
    path: &Path,
    midi_name: &str,
    sender: &Sender<NativeAiEvent>,
) -> Result<(), String> {
    report(sender, "正在解码音频…", 0.01);
    let loaded = load(path, Resampler::Rubato).map_err(|error| format!("无法读取音频：{error}"))?;
    if loaded.source.duration_s > MAX_AUDIO_SECONDS {
        return Err("音频超过 10 分钟，暂不适合转换".to_string());
    }
    if loaded.samples.is_empty() {
        return Err("音频为空，无法识别音符".to_string());
    }

    report(sender, "正在加载 AI 模型…", 0.06);
    let windows = basic_pitch::window::window_count(loaded.samples.len());
    let backend = ProgressBackend::new(sender.clone(), windows)
        .map_err(|error| format!("无法加载 AI 模型：{error}"))?;
    let threads = std::thread::available_parallelism()
        .unwrap_or(NonZeroUsize::MIN)
        .min(NonZeroUsize::new(4).expect("four is non-zero"));
    let transcriber = BasicPitch::with_backend(backend).with_threads(threads);

    report(sender, "正在识别音符…", 0.10);
    let transcription = transcriber
        .transcribe(&loaded.samples)
        .map_err(|error| format!("音频识别失败：{error}"))?;
    if transcription.notes.is_empty() {
        return Err("没有识别到音符，请尝试旋律或节奏更清晰的音频。".to_string());
    }

    report(sender, "正在生成 MIDI 文件…", 0.98);
    let bytes = transcription
        .to_midi(&Default::default())
        .map_err(|error| format!("生成 MIDI 失败：{error}"))?;
    let _ = sender.send(NativeAiEvent::Done {
        midi_name: midi_name.to_string(),
        bytes,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::midi::MidiFile;
    use std::f32::consts::TAU;
    use std::sync::mpsc;
    use std::time::Duration;

    fn write_melody_wav(path: &Path) {
        let sample_rate = 22_050u32;
        let notes = [
            261.63_f32, 293.66, 329.63, 392.0, 440.0, 392.0, 329.63, 261.63,
        ];
        let mut samples = Vec::new();
        for frequency in notes {
            let count = (sample_rate as f32 * 0.4) as usize;
            for index in 0..count {
                let envelope = (index as f32 / 220.0).min(1.0)
                    * ((count - index) as f32 / 441.0).min(1.0);
                let phase = TAU * frequency * index as f32 / sample_rate as f32;
                samples.push((phase.sin() * envelope * 0.45 * 32767.0) as i16);
            }
        }
        let data_len = samples.len() * 2;
        let mut wav = Vec::with_capacity(44 + data_len);
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(data_len as u32).to_le_bytes());
        for sample in samples {
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        std::fs::write(path, wav).expect("write test melody");
    }

    #[test]
    fn transcribes_melody_to_valid_midi() {
        let directory =
            std::env::temp_dir().join(format!("go-midi-native-ai-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("create temp directory");
        let path = directory.join("ai-test-melody.wav");
        write_melody_wav(&path);

        let (sender, receiver) = mpsc::channel();
        transcribe_file(&path, "ai-test-melody (AI).mid".to_string(), sender);
        let mut generated = None;
        loop {
            match receiver
                .recv_timeout(Duration::from_secs(120))
                .expect("AI worker should report a result")
            {
                NativeAiEvent::Progress { .. } => {}
                NativeAiEvent::Done { midi_name, bytes } => {
                    generated = Some((midi_name, bytes));
                    break;
                }
                NativeAiEvent::Failed { message } => panic!("AI transcription failed: {message}"),
            }
        }
        let _ = std::fs::remove_dir_all(&directory);

        let (midi_name, bytes) = generated.expect("MIDI result");
        assert_eq!(midi_name, "ai-test-melody (AI).mid");
        let midi = MidiFile::from_bytes(&bytes, midi_name).expect("valid Standard MIDI File");
        assert!(midi.total_notes > 0, "transcription should contain notes");
    }
}
