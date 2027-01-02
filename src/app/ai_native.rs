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
use basic_pitch::{BasicPitch, NoteEvent, Posteriorgrams};
use basic_pitch_cli::audio::load;
use basic_pitch_cli::resample::Resampler;

use super::NativeAiEvent;

const MAX_AUDIO_SECONDS: f64 = 600.0;
const MIDI_PPQ: u16 = 480;
const MIDI_TICKS_PER_SECOND: f64 = 960.0;

struct MidiEvent {
    tick: u32,
    order: u8,
    bytes: Vec<u8>,
}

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

fn push_vlq(bytes: &mut Vec<u8>, mut value: u32) {
    let mut buffer = [0u8; 5];
    let mut length = 0;
    loop {
        buffer[length] = (value & 0x7f) as u8;
        length += 1;
        value >>= 7;
        if value == 0 {
            break;
        }
    }
    for index in (0..length).rev() {
        bytes.push(buffer[index] | if index > 0 { 0x80 } else { 0 });
    }
}

/// Keep the highest sounding line as the melody and the remaining notes as the
/// accompaniment. This is a lightweight skyline heuristic, not source separation.
fn split_melody_and_accompaniment(
    notes: &[NoteEvent],
) -> (Vec<&NoteEvent>, Vec<&NoteEvent>) {
    let mut ordered: Vec<&NoteEvent> = notes.iter().collect();
    ordered.sort_by(|left, right| {
        left.start_s
            .total_cmp(&right.start_s)
            .then_with(|| right.pitch.cmp(&left.pitch))
            .then_with(|| right.duration_s().total_cmp(&left.duration_s()))
    });
    let mut melody = Vec::new();
    let mut accompaniment = Vec::new();
    let mut melody_end = f64::NEG_INFINITY;
    let mut melody_pitch = 0u8;
    for note in ordered {
        let overlaps = note.start_s < melody_end - 0.06;
        let higher = !melody.is_empty() && note.pitch > melody_pitch.saturating_add(1);
        if melody.is_empty() || !overlaps || higher {
            melody.push(note);
            melody_end = note.end_s;
            melody_pitch = note.pitch;
        } else {
            accompaniment.push(note);
        }
    }
    (melody, accompaniment)
}

fn encode_track(
    name: &str,
    channel: u8,
    notes: &[&NoteEvent],
    include_tempo: bool,
) -> Vec<u8> {
    let mut events = Vec::new();
    if include_tempo {
        events.push(MidiEvent {
            tick: 0,
            order: 0,
            bytes: vec![0xff, 0x51, 0x03, 0x07, 0xa1, 0x20],
        });
    }
    let mut name_event = vec![0xff, 0x03];
    push_vlq(&mut name_event, name.len() as u32);
    name_event.extend_from_slice(name.as_bytes());
    events.push(MidiEvent {
        tick: 0,
        order: 1,
        bytes: name_event,
    });
    events.push(MidiEvent {
        tick: 0,
        order: 2,
        bytes: vec![0xc0 | channel, 0],
    });
    for note in notes {
        let start =
            (note.start_s.max(0.0) * MIDI_TICKS_PER_SECOND).round() as u32;
        let duration = ((note.end_s - note.start_s).max(0.0) * MIDI_TICKS_PER_SECOND)
            .round()
            .max(30.0) as u32;
        let pitch = note.pitch.min(127);
        let velocity = note.velocity().max(1);
        events.push(MidiEvent {
            tick: start,
            order: 4,
            bytes: vec![0x90 | channel, pitch, velocity],
        });
        events.push(MidiEvent {
            tick: start.saturating_add(duration),
            order: 3,
            bytes: vec![0x80 | channel, pitch, 0],
        });
    }
    let last_tick = events.iter().map(|event| event.tick).max().unwrap_or(0);
    events.push(MidiEvent {
        tick: last_tick.saturating_add(1),
        order: 5,
        bytes: vec![0xff, 0x2f, 0x00],
    });
    events.sort_by(|left, right| {
        left.tick
            .cmp(&right.tick)
            .then_with(|| left.order.cmp(&right.order))
    });

    let mut track = Vec::new();
    let mut previous_tick = 0u32;
    for event in events {
        push_vlq(&mut track, event.tick - previous_tick);
        previous_tick = event.tick;
        track.extend_from_slice(&event.bytes);
    }
    track
}

/// Write a Format-1 SMF with exactly two instrument tracks: Melody and
/// Accompaniment. Tempo metadata lives in the Melody track so the app's track
/// count is the two audible parts, without a separate conductor track.
fn notes_to_two_track_midi(notes: &[NoteEvent]) -> Vec<u8> {
    let (melody, accompaniment) = split_melody_and_accompaniment(notes);
    let tracks = [
        encode_track("Melody", 0, &melody, true),
        encode_track("Accompaniment", 1, &accompaniment, false),
    ];
    let mut midi = Vec::new();
    midi.extend_from_slice(b"MThd");
    midi.extend_from_slice(&6u32.to_be_bytes());
    midi.extend_from_slice(&1u16.to_be_bytes());
    midi.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
    midi.extend_from_slice(&MIDI_PPQ.to_be_bytes());
    for track in tracks {
        midi.extend_from_slice(b"MTrk");
        midi.extend_from_slice(&(track.len() as u32).to_be_bytes());
        midi.extend_from_slice(&track);
    }
    midi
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
    let bytes = notes_to_two_track_midi(&transcription.notes);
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

    fn note(start_s: f64, end_s: f64, pitch: u8) -> NoteEvent {
        NoteEvent {
            start_frame: 0,
            end_frame: 1,
            start_s,
            end_s,
            pitch,
            amplitude: 0.8,
            pitch_bends: None,
        }
    }

    #[test]
    fn splits_chord_skyline_into_melody_and_accompaniment() {
        let notes = [
            note(0.0, 0.5, 60),
            note(0.0, 0.5, 64),
            note(0.0, 0.5, 67),
            note(0.5, 1.0, 62),
            note(0.5, 1.0, 65),
            note(0.5, 1.0, 69),
        ];
        let (melody, accompaniment) = split_melody_and_accompaniment(&notes);
        assert_eq!(
            melody.iter().map(|event| event.pitch).collect::<Vec<_>>(),
            vec![67, 69]
        );
        assert_eq!(accompaniment.len(), 4);

        let bytes = notes_to_two_track_midi(&notes);
        let midi = MidiFile::from_bytes(&bytes, "two-tracks (AI).mid".to_string())
            .expect("valid two-track MIDI");
        assert_eq!(midi.tracks.len(), 2);
        assert_eq!(midi.tracks[0].name, "Melody");
        assert_eq!(midi.tracks[0].note_count, 2);
        assert_eq!(midi.tracks[1].name, "Accompaniment");
        assert_eq!(midi.tracks[1].note_count, 4);
        assert_eq!(midi.total_notes, 6);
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
        assert_eq!(midi.tracks.len(), 2);
        assert_eq!(midi.tracks[0].name, "Melody");
        assert_eq!(midi.tracks[1].name, "Accompaniment");
        assert!(midi.total_notes > 0, "transcription should contain notes");
    }
}
