//! 「修改与调整」Stepper 步骤：钢琴卷帘预览、节拍设置和确认导出。

use std::sync::Arc;

use gpui_kit::base::ElementExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _, Toggle};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, IconName, Sizable as _, Size, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use web_time::Instant;

use super::{AiTranscriptionState, AppView, ToastKind};
use crate::core::engine::{Engine, EngineStatus};
use crate::core::midi::{MidiFile, RawNote};
use crate::theme::*;

const EDITOR_BG: u32 = 0x13171D;
const EDITOR_ROW: u32 = 0x181D25;
const EDITOR_ROW_BLACK: u32 = 0x11151A;
const EDITOR_GRID: u32 = 0x2A323F;
const EDITOR_TEXT: u32 = 0xDCE4EF;
const EDITOR_MUTED: u32 = 0x91A0B5;
const EDITOR_ACCENT: u32 = 0x2DD4BF;
const TRACK_PALETTE: [u32; 23] = [
    0xF6717A, 0x3874EC, 0xF4FF3B, 0x79D768, 0x9A38F1, 0xEE8E3B, 0x3FFAFE, 0xFE86DF,
    0xD55ACF, 0x86FE9A, 0xCDC940, 0x978EFF, 0xF7DF95, 0x47F93B, 0xF83B8E, 0xFD3BFC,
    0xA0FF5A, 0xFEA38B, 0x88FEE9, 0x42FCAB, 0x3F40FD, 0xE8503A, 0x3FC4EC,
];

#[derive(Clone, Debug)]
pub(crate) struct AiEditorState {
    pub(crate) midi_path: String,
    pub(crate) bpm: f64,
    pub(crate) original_bpm: f64,
    pub(crate) time_signature: (u8, u32),
    pub(crate) original_time_signature: (u8, u32),
    pub(crate) follow_performance: bool,
    pub(crate) follow_playhead: bool,
    pub(crate) zoom_seconds: f64,
    pub(crate) view_start: f64,
    pub(crate) playhead: f64,
    pub(crate) playing: bool,
    pub(crate) play_started_at: Option<Instant>,
    pub(crate) play_started_position: f64,
    pub(crate) solo_track: Option<usize>,
    pub(crate) muted_tracks: Vec<bool>,
    pub(crate) hovered_track: Option<usize>,
}

impl AiEditorState {
    pub(crate) fn new(
        midi_path: String,
        bpm: f64,
        time_signature: (u8, u32),
        track_count: usize,
    ) -> Self {
        Self {
            midi_path,
            bpm: bpm.clamp(40.0, 240.0),
            original_bpm: bpm.clamp(40.0, 240.0),
            time_signature,
            original_time_signature: time_signature,
            follow_performance: false,
            follow_playhead: true,
            zoom_seconds: 16.0,
            view_start: 0.0,
            playhead: 0.0,
            playing: false,
            play_started_at: None,
            play_started_position: 0.0,
            solo_track: None,
            muted_tracks: vec![false; track_count],
            hovered_track: None,
        }
    }

    fn track_is_audible(&self, index: usize) -> bool {
        let muted = self.muted_tracks.get(index).copied().unwrap_or(false);
        match self.solo_track {
            Some(solo) => solo == index && !muted,
            None => !muted,
        }
    }
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> u32 {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue.rem_euclid(360.0) / 60.0;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (red, green, blue) = match sector.floor() as i32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let offset = lightness - chroma / 2.0;
    let channel = |value: f32| ((value + offset).clamp(0.0, 1.0) * 255.0).round() as u32;
    (channel(red) << 16) | (channel(green) << 8) | channel(blue)
}

/// High-contrast colours ordered by perceptual distance. The first eight avoid
/// all "second green" / "second yellow" collisions that a naïve evenly-spaced
/// hue wheel produces for a typical multi-instrument transcription.
fn track_color(index: usize, _total: usize) -> u32 {
    if let Some(&color) = TRACK_PALETTE.get(index) {
        return color;
    }
    // Extremely long track lists: keep producing distinct colours after the
    // hand-curated palette, avoiding exact collisions with it.
    let mut hue =
        (((index - TRACK_PALETTE.len()) as f32 * 137.508) + 13.0).rem_euclid(360.0);
    loop {
        let candidate = hsl_to_rgb(hue, 0.68, 0.62);
        let duplicated = TRACK_PALETTE.contains(&candidate)
            || (TRACK_PALETTE.len()..index)
                .any(|previous| {
                    hsl_to_rgb(
                        (((previous - TRACK_PALETTE.len()) as f32 * 137.508) + 13.0)
                            .rem_euclid(360.0),
                        0.68,
                        0.62,
                    ) == candidate
                });
        if !duplicated {
            return candidate;
        }
        hue = (hue + 137.508).rem_euclid(360.0);
    }
}

fn signature_label((numerator, denominator): (u8, u32)) -> String {
    format!("{numerator}/{denominator}")
}

fn clamp_ai_zoom(span: f64, duration: f64) -> f64 {
    let maximum = duration.max(0.05);
    let minimum = maximum.min(0.5);
    span.clamp(minimum, maximum)
}

/// Return `(visible_start_seconds, visible_span_seconds)`. A following view
/// keeps the playhead centred; a manually zoomed view stays at `view_start`.
fn ai_visible_window(editor: &AiEditorState, duration: f64) -> (f64, f64) {
    let duration = duration.max(0.05);
    let span = clamp_ai_zoom(editor.zoom_seconds, duration);
    let maximum_start = (duration - span).max(0.0);
    let start = if editor.follow_playhead {
        (editor.playhead - span / 2.0).clamp(0.0, maximum_start)
    } else {
        editor.view_start.clamp(0.0, maximum_start)
    };
    (start, span)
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

struct EditEvent {
    tick: u32,
    order: u8,
    bytes: Vec<u8>,
}

/// Serialize the parsed AI draft with a new constant tempo and time signature.
/// The generated file is a simple constant-tempo SMF, so note times in seconds
/// are converted back to ticks with the current `midi.bpm` before writing.
pub(crate) fn encode_adjusted_midi(
    midi: &MidiFile,
    bpm: f64,
    time_signature: (u8, u32),
) -> Vec<u8> {
    let bpm = bpm.clamp(40.0, 240.0);
    let tempo_us = (60_000_000.0 / bpm).round().clamp(1_000.0, 100_000_000.0) as u32;
    let old_bpm = if midi.bpm > 0.0 { midi.bpm } else { 120.0 };
    let ticks_per_second = old_bpm * 480.0 / 60.0;
    let numerator = time_signature.0.max(1);
    let denominator = time_signature.1.max(1);
    let denominator_power = denominator.trailing_zeros().min(8) as u8;

    let mut chunks: Vec<Vec<u8>> = Vec::new();
    for (track_index, notes) in midi.notes_by_track.iter().enumerate() {
        let mut events = Vec::new();
        if track_index == 0 {
            events.push(EditEvent {
                tick: 0,
                order: 0,
                bytes: vec![0xff, 0x51, 0x03, (tempo_us >> 16) as u8, (tempo_us >> 8) as u8, tempo_us as u8],
            });
            events.push(EditEvent {
                tick: 0,
                order: 1,
                bytes: vec![0xff, 0x58, 0x04, numerator, denominator_power, 24, 8],
            });
        }
        let name = midi
            .tracks
            .get(track_index)
            .map(|track| track.display_name(track_index))
            .unwrap_or_else(|| format!("Track {}", track_index + 1));
        let mut name_event = vec![0xff, 0x03];
        push_vlq(&mut name_event, name.len() as u32);
        name_event.extend_from_slice(name.as_bytes());
        events.push(EditEvent {
            tick: 0,
            order: 2,
            bytes: name_event,
        });

        let first_note = notes.first();
        let channel = first_note.map(|note| note.channel.min(15)).unwrap_or(0);
        let program = first_note.map(|note| note.program).unwrap_or(0);
        events.push(EditEvent {
            tick: 0,
            order: 3,
            bytes: vec![0xc0 | channel, program],
        });
        for note in notes {
            let start = (note.start_s.max(0.0) * ticks_per_second).round() as u32;
            let duration = (note.duration.max(0.0) * ticks_per_second)
                .round()
                .max(30.0) as u32;
            events.push(EditEvent {
                tick: start,
                order: 5,
                bytes: vec![0x90 | channel, note.pitch.min(127), note.velocity.max(1)],
            });
            events.push(EditEvent {
                tick: start.saturating_add(duration),
                order: 4,
                bytes: vec![0x80 | channel, note.pitch.min(127), 0],
            });
        }
        let last_tick = events.iter().map(|event| event.tick).max().unwrap_or(0);
        events.push(EditEvent {
            tick: last_tick.saturating_add(1),
            order: 6,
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
        chunks.push(track);
    }

    let mut midi_bytes = Vec::new();
    midi_bytes.extend_from_slice(b"MThd");
    midi_bytes.extend_from_slice(&6u32.to_be_bytes());
    midi_bytes.extend_from_slice(&1u16.to_be_bytes());
    midi_bytes.extend_from_slice(&(chunks.len() as u16).to_be_bytes());
    midi_bytes.extend_from_slice(&480u16.to_be_bytes());
    for track in chunks {
        midi_bytes.extend_from_slice(b"MTrk");
        midi_bytes.extend_from_slice(&(track.len() as u32).to_be_bytes());
        midi_bytes.extend_from_slice(&track);
    }
    midi_bytes
}

/// Recognize the byte-exact canonical export written by GO_MIDI!'s AI editor.
/// Used only for a one-time backfill of older AI tracks whose origin predates
/// the persistent `ai_generated_files` marker (files may also have been renamed).
pub(crate) fn looks_like_ai_export(bytes: &[u8], name: &str) -> bool {
    let Ok(mut midi) = MidiFile::from_bytes(bytes, name.to_string()) else {
        return false;
    };
    if midi.total_notes == 0 {
        return false;
    }
    midi.remove_empty_tracks();
    encode_adjusted_midi(&midi, midi.bpm, midi.time_signature) == bytes
}

impl AppView {
    pub(crate) fn poll_ai_editor(&mut self) -> bool {
        #[cfg(target_family = "wasm")]
        if let Some(engine) = self.ai_preview_engine.as_ref() {
            engine.web_tick();
        }
        let Some(editor) = self.ai_edit.as_ref() else {
            return false;
        };
        if !editor.playing {
            return false;
        }
        let duration = self
            .midi_cache
            .get(&editor.midi_path)
            .map(|midi| midi.length)
            .unwrap_or(0.0);
        let Some(editor) = self.ai_edit.as_mut() else {
            return false;
        };
        let started_at = editor.play_started_at.unwrap_or_else(Instant::now);
        let position = editor.play_started_position + started_at.elapsed().as_secs_f64();
        let finished = position >= duration;
        if finished {
            editor.playhead = duration.max(0.0);
            editor.playing = false;
            editor.play_started_at = None;
        } else {
            editor.playhead = position.max(0.0);
        }
        if finished {
            self.release_ai_preview_engine();
        }
        true
    }

    fn ensure_ai_preview_engine(&mut self) -> Arc<Engine> {
        if let Some(engine) = self.ai_preview_engine.as_ref() {
            return engine.clone();
        }
        let engine = Engine::new(
            self.keymap.clone(),
            self.config.channels.clone(),
            self.config.options(),
            1.0,
        );
        engine.set_audition_mode(true);
        self.ai_preview_engine = Some(engine.clone());
        engine
    }

    fn ai_preview_midi(&self) -> Option<Arc<MidiFile>> {
        let editor = self.ai_edit.as_ref()?;
        let midi = self.midi_cache.get(&editor.midi_path)?.clone();
        let mut preview = (*midi).clone();
        for (index, notes) in preview.notes_by_track.iter_mut().enumerate() {
            if !editor.track_is_audible(index) {
                notes.clear();
            }
        }
        preview.total_notes = preview.notes_by_track.iter().map(Vec::len).sum();
        Some(Arc::new(preview))
    }

    fn refresh_ai_preview_audio(&mut self) {
        if !self.ai_edit.as_ref().is_some_and(|editor| editor.playing) {
            return;
        }
        let Some(preview) = self.ai_preview_midi() else {
            return;
        };
        let position = self.ai_edit.as_ref().map(|editor| editor.playhead).unwrap_or(0.0);
        if self.engine.snapshot().status != EngineStatus::Idle {
            self.engine.stop();
            self.snapshot = self.engine.snapshot();
        }
        // MIDI_MAPPER (Microsoft GS Wavetable Synth) allows only one open
        // handle. Relinquish the main 试听模式 output before starting our own
        // engine, and remember to restore it once the preview stops.
        if self.engine.snapshot().audition {
            self.engine.set_audition_mode(false);
            self.snapshot = self.engine.snapshot();
            self.ai_preview_restore_audition = true;
            if !self
                .engine
                .wait_until_audition_device_closed(std::time::Duration::from_secs(2))
            {
                if let Some(editor) = self.ai_edit.as_mut() {
                    editor.playing = false;
                    editor.play_started_at = None;
                }
                self.release_ai_preview_engine();
                return;
            }
        }
        let engine = self.ensure_ai_preview_engine();
        engine.load_midi(preview);
        if position > 0.0 {
            engine.seek(position);
        }
        engine.play();
    }

    fn release_ai_preview_engine(&mut self) {
        if let Some(engine) = self.ai_preview_engine.take() {
            engine.pause();
            engine.shutdown();
        }
        if self.ai_preview_restore_audition {
            self.ai_preview_restore_audition = false;
            self.engine.set_audition_mode(true);
            self.snapshot = self.engine.snapshot();
        }
    }

    pub(crate) fn stop_ai_preview_playback(&mut self) {
        let _ = self.poll_ai_editor();
        if let Some(editor) = self.ai_edit.as_mut() {
            editor.playing = false;
            editor.play_started_at = None;
        }
        self.release_ai_preview_engine();
    }

    fn toggle_ai_adjustment_play(&mut self, cx: &mut Context<Self>) {
        let _ = self.poll_ai_editor();
        let Some(playing) = self.ai_edit.as_ref().map(|editor| editor.playing) else {
            return;
        };
        if playing {
            self.stop_ai_preview_playback();
        } else {
            let duration = self
                .ai_edit
                .as_ref()
                .and_then(|editor| self.midi_cache.get(&editor.midi_path))
                .map(|midi| midi.length)
                .unwrap_or(0.0);
            let Some(editor) = self.ai_edit.as_mut() else {
                return;
            };
            if editor.playhead >= duration {
                editor.playhead = 0.0;
            }
            editor.play_started_at = Some(Instant::now());
            editor.play_started_position = editor.playhead;
            editor.playing = true;
            self.refresh_ai_preview_audio();
        }
        cx.notify();
    }

    fn restart_ai_adjustment_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(editor) = self.ai_edit.as_mut() {
            editor.playhead = 0.0;
            editor.view_start = 0.0;
            editor.play_started_position = 0.0;
            if editor.playing {
                editor.play_started_at = Some(Instant::now());
            }
        }
        if self.ai_edit.as_ref().is_some_and(|editor| editor.playing) {
            self.refresh_ai_preview_audio();
        }
        cx.notify();
    }

    fn set_ai_follow_playhead(&mut self, follow: bool, cx: &mut Context<Self>) {
        let duration = self.ai_editor_display_duration();
        if let Some(editor) = self.ai_edit.as_mut() {
            if !follow && editor.follow_playhead {
                if let Some(duration) = duration {
                    let (start, span) = ai_visible_window(editor, duration);
                    editor.view_start = start;
                    editor.zoom_seconds = span;
                }
            }
            editor.follow_playhead = follow;
        }
        cx.notify();
    }

    fn toggle_ai_track_solo(&mut self, index: usize, cx: &mut Context<Self>) {
        let _ = self.poll_ai_editor();
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        if editor.solo_track == Some(index) {
            editor.solo_track = None;
        } else {
            editor.solo_track = Some(index);
            if let Some(muted) = editor.muted_tracks.get_mut(index) {
                *muted = false;
            }
        }
        self.refresh_ai_preview_audio();
        cx.notify();
    }

    fn toggle_ai_track_mute(&mut self, index: usize, cx: &mut Context<Self>) {
        let _ = self.poll_ai_editor();
        if let Some(editor) = self.ai_edit.as_mut() {
            if let Some(muted) = editor.muted_tracks.get_mut(index) {
                *muted = !*muted;
            }
        }
        self.refresh_ai_preview_audio();
        cx.notify();
    }

    fn set_ai_hovered_track(
        &mut self,
        index: usize,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        let next = if hovered {
            Some(index)
        } else if editor.hovered_track == Some(index) {
            None
        } else {
            editor.hovered_track
        };
        if editor.hovered_track != next {
            editor.hovered_track = next;
            cx.notify();
        }
    }

    fn set_ai_follow_performance(&mut self, follow: bool, cx: &mut Context<Self>) {
        self.stop_ai_preview_playback();
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        editor.follow_performance = follow;
        if follow {
            editor.bpm = editor.original_bpm;
        }
        editor.playing = false;
        editor.play_started_at = None;
        editor.playhead = 0.0;
        editor.view_start = 0.0;
        cx.notify();
    }

    fn set_ai_adjustment_bpm(&mut self, next_bpm: f64, cx: &mut Context<Self>) {
        self.stop_ai_preview_playback();
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        // `midi_cache` is the current encoded draft: after one confirmation its
        // tempo is already the edited value, so scale from the draft's own BPM.
        let base_bpm = self
            .midi_cache
            .get(&editor.midi_path)
            .map(|midi| midi.bpm)
            .unwrap_or(editor.original_bpm);
        let previous_bpm = editor.bpm.max(40.0);
        let next_bpm = next_bpm.clamp(40.0, 240.0);
        editor.bpm = next_bpm;
        editor.follow_performance = false;
        editor.playing = false;
        editor.play_started_at = None;
        let original_duration = self
            .midi_cache
            .get(&editor.midi_path)
            .map(|midi| midi.length)
            .unwrap_or(0.0);
        let duration = original_duration * base_bpm / next_bpm;
        editor.playhead = (editor.playhead * previous_bpm / next_bpm).clamp(0.0, duration);
        let zoom_factor = previous_bpm / next_bpm;
        editor.zoom_seconds = clamp_ai_zoom(editor.zoom_seconds * zoom_factor, duration);
        editor.view_start = (editor.view_start * zoom_factor)
            .clamp(0.0, (duration - editor.zoom_seconds).max(0.0));
        cx.notify();
    }

    fn set_ai_adjustment_time_signature(
        &mut self,
        time_signature: (u8, u32),
        cx: &mut Context<Self>,
    ) {
        self.stop_ai_preview_playback();
        if let Some(editor) = self.ai_edit.as_mut() {
            editor.time_signature = time_signature;
            editor.playing = false;
            editor.play_started_at = None;
            editor.playhead = 0.0;
            editor.view_start = 0.0;
        }
        cx.notify();
    }

    fn reset_ai_adjustments(&mut self, cx: &mut Context<Self>) {
        self.stop_ai_preview_playback();
        if let Some(editor) = self.ai_edit.as_mut() {
            editor.bpm = editor.original_bpm;
            editor.time_signature = editor.original_time_signature;
            editor.follow_performance = false;
            editor.playing = false;
            editor.play_started_at = None;
            editor.playhead = 0.0;
            editor.view_start = 0.0;
        }
        cx.notify();
    }

    pub(crate) fn confirm_ai_adjustments(&mut self, cx: &mut Context<Self>) {
        self.stop_ai_preview_playback();
        if let Some(engine) = self.ai_preview_engine.as_ref() {
            engine.stop();
        }
        let Some(editor) = self.ai_edit.clone() else {
            return;
        };
        let (source_name, midi_name, midi_path, added_to) = match &self.ai_transcription {
            AiTranscriptionState::Adjusting {
                source_name,
                midi_name,
                midi_path,
                added_to,
                ..
            } => (
                source_name.clone(),
                midi_name.clone(),
                midi_path.clone(),
                added_to.clone(),
            ),
            _ => return,
        };
        let Some(midi) = self.midi_cache.get(&midi_path).cloned() else {
            self.toast(ToastKind::Error, "找不到待调整的 MIDI 草稿", cx);
            return;
        };
        let bytes = encode_adjusted_midi(&midi, editor.bpm, editor.time_signature);
        #[cfg(not(target_family = "wasm"))]
        if let Err(error) = std::fs::write(&midi_path, &bytes) {
            self.toast(
                ToastKind::Error,
                format!("无法写入 midishow：{error}"),
                cx,
            );
            return;
        }
        let adjusted = match MidiFile::from_bytes(&bytes, midi_name.clone()) {
            Ok(parsed) => Arc::new(parsed),
            Err(error) => {
                self.toast(
                    ToastKind::Error,
                    format!("调整后的 MIDI 无法解析：{}", error),
                    cx,
                );
                return;
            }
        };
        let note_count = adjusted.total_notes;
        let duration = adjusted.length;
        self.midi_cache.insert(midi_path.clone(), adjusted);
        self.ai_transcription = AiTranscriptionState::Ready {
            source_name,
            midi_name,
            midi_path,
            note_count,
            duration,
            added_to,
        };
        cx.notify();
    }

    fn ai_editor_display_duration(&self) -> Option<f64> {
        let editor = self.ai_edit.as_ref()?;
        let midi = self.midi_cache.get(&editor.midi_path)?;
        let scale = if editor.bpm > 0.0 {
            midi.bpm / editor.bpm
        } else {
            1.0
        };
        Some((midi.length * scale).max(0.05))
    }

    fn zoom_ai_roll(
        &mut self,
        delta_y: f32,
        anchor_fraction: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        let Some(duration) = self.ai_editor_display_duration() else {
            return;
        };
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        let (old_start, old_span) = ai_visible_window(editor, duration);
        let new_span = clamp_ai_zoom(old_span * (-(delta_y as f64) * 0.14).exp(), duration);
        let fraction = anchor_fraction.unwrap_or(0.5).clamp(0.0, 1.0);
        let anchor_time = old_start + old_span * fraction;
        let maximum_start = (duration - new_span).max(0.0);
        editor.zoom_seconds = new_span;
        editor.view_start = (anchor_time - new_span * fraction).clamp(0.0, maximum_start);
        editor.follow_playhead = false;
        cx.notify();
    }

    fn pan_ai_roll(&mut self, delta: f32, cx: &mut Context<Self>) {
        let Some(duration) = self.ai_editor_display_duration() else {
            return;
        };
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        let (start, span) = ai_visible_window(editor, duration);
        let maximum_start = (duration - span).max(0.0);
        let delta_seconds = (delta as f64) * span * 0.09;
        editor.zoom_seconds = span;
        editor.view_start = (start - delta_seconds).clamp(0.0, maximum_start);
        editor.follow_playhead = false;
        cx.notify();
    }

    fn on_ai_roll_scroll(
        &mut self,
        event: &ScrollEvent,
        cx: &mut Context<Self>,
    ) {
        let (delta_x, delta_y) = match event.delta {
            ScrollDelta::Pixels(point) => (point.x.as_f32() / 50.0, point.y.as_f32() / 50.0),
            ScrollDelta::Lines(point) => (point.x, point.y),
        };
        if event.modifiers.shift {
            self.pan_ai_roll(delta_x + delta_y, cx);
            return;
        }
        if delta_x.abs() > delta_y.abs() && delta_x != 0.0 {
            self.pan_ai_roll(delta_x, cx);
            return;
        }
        if delta_y == 0.0 {
            return;
        }
        let anchor = self.ai_roll_bounds.and_then(|bounds| {
            let width = bounds.size.width.as_f32();
            if width <= 0.0 {
                return None;
            }
            Some(
                ((event.position.x.as_f32() - bounds.origin.x.as_f32()) / width)
                    .clamp(0.0, 1.0) as f64,
            )
        });
        self.zoom_ai_roll(delta_y, anchor, cx);
    }

    fn on_ai_roll_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Left {
            return;
        }
        let Some(duration) = self.ai_editor_display_duration() else {
            return;
        };
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        let (start, _) = ai_visible_window(editor, duration);
        self.ai_roll_pan = Some((event.position.x.as_f32(), start));
        cx.notify();
    }

    fn on_ai_roll_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.ai_roll_pan = None;
            return;
        }
        let Some((start_x, drag_start)) = self.ai_roll_pan else {
            return;
        };
        let delta_x = event.position.x.as_f32() - start_x;
        if delta_x.abs() < 1.0 {
            return;
        }
        let Some(bounds) = self.ai_roll_bounds else {
            return;
        };
        let width = bounds.size.width.as_f32();
        if width <= 0.0 {
            return;
        }
        let Some(duration) = self.ai_editor_display_duration() else {
            return;
        };
        let Some(editor) = self.ai_edit.as_mut() else {
            return;
        };
        let span = clamp_ai_zoom(editor.zoom_seconds, duration);
        let maximum_start = (duration - span).max(0.0);
        editor.zoom_seconds = span;
        editor.view_start =
            (drag_start - delta_x as f64 / width as f64 * span).clamp(0.0, maximum_start);
        editor.follow_playhead = false;
        cx.notify();
    }

    fn on_ai_roll_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left {
            self.ai_roll_pan = None;
            cx.notify();
        }
    }

    pub(crate) fn render_ai_adjustment_panel(&self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let Some(editor) = self.ai_edit.as_ref() else {
            return div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child("没有待调整的 MIDI 草稿");
        };
        let Some(midi) = self.midi_cache.get(&editor.midi_path) else {
            return div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .child("找不到待调整的 MIDI 草稿");
        };
        let draft_name = match &self.ai_transcription {
            AiTranscriptionState::Adjusting { midi_name, .. } => midi_name.clone(),
            _ => "AI 草稿".to_string(),
        };
        let midi = midi.clone();
        let scale = if editor.bpm > 0.0 {
            midi.bpm / editor.bpm
        } else {
            1.0
        };
        let duration = (midi.length * scale).max(0.05);
        let (window_start, window_span) = ai_visible_window(editor, duration);
        let window_end = window_start + window_span;
        let to_fraction = |time: f64| -> f32 {
            ((time - window_start) / window_span).clamp(0.0, 1.0) as f32
        };

        let all_notes: Vec<&RawNote> = midi.notes_by_track.iter().flatten().collect();
        let (mut min_pitch, mut max_pitch) = (127u8, 0u8);
        for note in &all_notes {
            min_pitch = min_pitch.min(note.pitch);
            max_pitch = max_pitch.max(note.pitch);
        }
        if all_notes.is_empty() {
            min_pitch = 48;
            max_pitch = 72;
        }
        let owned_rows = (max_pitch.saturating_sub(min_pitch) + 1) as usize;
        let rows = owned_rows.clamp(24, 48);
        let low_pitch = (min_pitch as i32 - ((rows - owned_rows.min(rows)) / 2) as i32).max(0);
        let high_pitch = low_pitch + rows as i32 - 1;
        let black_key = |pitch: i32| matches!(pitch.rem_euclid(12), 1 | 3 | 6 | 8 | 10);

        let keyboard = div()
            .w(px(42.))
            .h_full()
            .flex()
            .flex_col()
            .children((0..rows).map(|row| {
                let pitch = high_pitch - row as i32;
                let is_c = pitch.rem_euclid(12) == 0;
                div()
                    .flex_1()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_end()
                    .pr_1()
                    .bg(col(if black_key(pitch) {
                        EDITOR_ROW_BLACK
                    } else {
                        EDITOR_ROW
                    }))
                    .when(is_c, |this| {
                        this.child(
                            div()
                                .text_size(px(9.))
                                .text_color(col(EDITOR_MUTED))
                                .child(format!("C{}", pitch / 12 - 1)),
                        )
                    })
            }));
        let row_count = rows as f32;
        let plot = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(col(EDITOR_BG))
            .children((0..rows).map(|row| {
                div()
                    .w_full()
                    .flex_1()
                    .bg(col(if black_key(high_pitch - row as i32) {
                        EDITOR_ROW_BLACK
                    } else {
                        EDITOR_ROW
                    }))
            }));

        let bar_seconds = 60.0 / editor.bpm * editor.time_signature.0.max(1) as f64;
        let first_bar = (window_start / bar_seconds).floor() as usize;
        let last_bar = (window_end / bar_seconds).ceil() as usize;
        let max_bars = 160usize;
        let mut plot = plot;
        for bar in first_bar..=last_bar.min(first_bar + max_bars) {
            let time = bar as f64 * bar_seconds;
            if time < window_start || time > window_end {
                continue;
            }
            plot = plot.child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(relative(to_fraction(time)))
                    .w(px(1.))
                    .bg(col(EDITOR_GRID).opacity(if bar == 0 { 0.45 } else { 0.8 })),
            );
        }
        for (track_index, notes) in midi.notes_by_track.iter().enumerate() {
            let color = track_color(track_index, midi.tracks.len());
            let note_opacity = if editor
                .hovered_track
                .is_some_and(|hovered| hovered != track_index)
            {
                0.14
            } else if editor.track_is_audible(track_index) {
                1.0
            } else {
                0.28
            };
            for note in notes {
                let start = note.start_s * scale;
                let end = (note.start_s + note.duration) * scale;
                if end <= window_start || start >= window_end {
                    continue;
                }
                let start_fraction = to_fraction(start.max(window_start));
                let end_fraction = to_fraction(end.min(window_end));
                let pitch = note.pitch as i32;
                if pitch < low_pitch || pitch > high_pitch {
                    continue;
                }
                let top = (high_pitch - pitch) as f32 / row_count;
                plot = plot.child(
                    div()
                        .absolute()
                        .left(relative(start_fraction))
                        .top(relative(top))
                        .w(relative((end_fraction - start_fraction).max(0.004)))
                        .h(relative((1.0 / row_count) * 0.82))
                        .rounded(px(2.))
                        .bg(col(color))
                        .opacity(note_opacity),
                );
            }
        }
        if editor.playhead >= window_start && editor.playhead <= window_end {
            plot = plot.child(
                div()
                    .absolute()
                    .top(px(0.))
                    .bottom(px(0.))
                    .left(relative(to_fraction(editor.playhead)))
                    .w(px(2.))
                    .bg(col(EDITOR_ACCENT)),
            );
        }
        let bounds_view = view.clone();
        let plot = plot
            .id("ai-roll-plot")
            .on_prepaint(move |bounds, _, cx| {
                bounds_view.update(cx, |this, _| {
                    this.ai_roll_bounds = Some(bounds);
                });
            })
            .on_scroll(cx.listener(|this, event, _, cx| {
                this.on_ai_roll_scroll(event, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.on_ai_roll_mouse_down(event, cx)),
            )
            .on_mouse_move(
                cx.listener(|this, event, _, cx| this.on_ai_roll_mouse_move(event, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.on_ai_roll_mouse_up(event, cx)),
            );

        let play_button = Button::new("ai-edit-play")
            .with_size(Size::Medium)
            .shadow_xs()
            .primary()
            .icon(if editor.playing {
                IconName::Pause
            } else {
                IconName::Play
            })
            .label(if editor.playing { "暂停" } else { "播放" })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_ai_adjustment_play(cx)));
        let follow_toggle = Toggle::new("ai-edit-follow")
            .with_size(Size::Medium)
            .checked(editor.follow_playhead)
            .label("跟随播放头")
            .on_click(cx.listener(|this, checked, _, cx| {
                this.set_ai_follow_playhead(*checked, cx)
            }));
        let toolbar = div()
            .h_flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(play_button)
            .child(follow_toggle)
            .child(
                div()
                    .font_family(if cfg!(target_family = "wasm") {
                        "JetBrains Mono"
                    } else {
                        "Consolas"
                    })
                    .text_size(px(11.5))
                    .text_color(col(MUTED))
                    .child(format!("{:.1}s / {:.1}s", editor.playhead, duration)),
            )
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(col(MUTED))
                    .child("滚轮缩放 · Shift+滚轮或按住拖动平移"),
            );

        let track_rows: Vec<_> = midi
            .tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let muted = editor.muted_tracks.get(index).copied().unwrap_or(false);
                let soloed = editor.solo_track == Some(index);
                let row_dimmed = editor
                    .hovered_track
                    .is_some_and(|hovered| hovered != index)
                    || !editor.track_is_audible(index);
                let hover_view = view.clone();
                let mut solo_button = Button::new(("ai-track-solo", index))
                    .with_size(Size::Medium)
                    .label("S")
                    .tooltip("S：独奏，只播放这个乐器");
                if soloed {
                    solo_button = solo_button.primary();
                }
                let mut mute_button = Button::new(("ai-track-mute", index))
                    .with_size(Size::Medium)
                    .icon(if muted {
                        gpui_kit::assets::IconName::VolumeX
                    } else {
                        gpui_kit::assets::IconName::Volume2
                    })
                    .tooltip(if muted { "取消静音" } else { "静音此乐器" });
                if muted {
                    mute_button = mute_button.primary();
                }
                div()
                    .id(("ai-track-row", index))
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .opacity(if row_dimmed { 0.5 } else { 1.0 })
                    .child(
                        div()
                            .size(px(12.))
                            .rounded(px(3.))
                            .bg(col(track_color(index, midi.tracks.len()))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .font_weight(if soloed {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(col(TEXT_SOFT))
                            .child(track.display_name(index)),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(MUTED))
                            .child(format!("{} 音符", track.note_count)),
                    )
                    .child(solo_button.on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_ai_track_solo(index, cx)
                    })))
                    .child(mute_button.on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_ai_track_mute(index, cx)
                    })))
                    .on_hover(move |hovered, _window, cx| {
                        hover_view.update(cx, |this, cx| {
                            this.set_ai_hovered_track(index, *hovered, cx)
                        });
                    })
            })
            .collect();
        let instrument_card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(CONTROL_RADIUS))
            .bg(col(SURFACE))
            .border_1()
            .border_color(col(BORDER_SOFT))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(col(TEXT_SOFT))
                    .child("乐器"),
            )
            .children(track_rows);

        let follow_performance_button = if editor.follow_performance {
            Button::new("ai-edit-follow-performance")
                .with_size(Size::Medium)
                .primary()
                .label("跟随演奏")
        } else {
            Button::new("ai-edit-follow-performance")
                .with_size(Size::Medium)
                .label("跟随演奏")
        }
        .on_click(cx.listener(|this, _, _, cx| this.set_ai_follow_performance(true, cx)));
        let fixed_performance_button = if editor.follow_performance {
            Button::new("ai-edit-fixed-performance")
                .with_size(Size::Medium)
                .label("固定速度")
        } else {
            Button::new("ai-edit-fixed-performance")
                .with_size(Size::Medium)
                .primary()
                .label("固定速度")
        }
        .on_click(cx.listener(|this, _, _, cx| this.set_ai_follow_performance(false, cx)));

        let bpm_display = div()
            .h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .font_family(if cfg!(target_family = "wasm") {
                        "JetBrains Mono"
                    } else {
                        "Consolas"
                    })
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(col(TEXT_SOFT))
                    .child(format!("{:.0}", editor.bpm)),
            )
            .child(div().text_size(px(10.5)).text_color(col(MUTED)).child("BPM"));
        let disabled = editor.follow_performance;
        let bpm_buttons = div()
            .h_flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("ai-edit-bpm-minus")
                    .with_size(Size::Medium)
                    .label("−2")
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let bpm = this.ai_edit.as_ref().map(|e| e.bpm).unwrap_or(120.0);
                        this.set_ai_adjustment_bpm(bpm - 2.0, cx)
                    })),
            )
            .child(
                Button::new("ai-edit-bpm-plus")
                    .with_size(Size::Medium)
                    .label("+2")
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let bpm = this.ai_edit.as_ref().map(|e| e.bpm).unwrap_or(120.0);
                        this.set_ai_adjustment_bpm(bpm + 2.0, cx)
                    })),
            )
            .child(
                Button::new("ai-edit-bpm-double")
                    .with_size(Size::Medium)
                    .label("×2")
                    .disabled(disabled)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let bpm = this.ai_edit.as_ref().map(|e| e.bpm).unwrap_or(120.0);
                        this.set_ai_adjustment_bpm(bpm * 2.0, cx)
                    })),
            );
        let selected_signature = editor.time_signature;
        let signature_view = view.clone();
        let signature_button = Button::new("ai-edit-signature")
            .with_size(Size::Medium)
            .label(signature_label(selected_signature))
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _window, _cx| {
                let mut menu = menu.min_w(px(140.));
                for signature in [(4u8, 4u32), (3, 4), (2, 4), (6, 8)] {
                    let view = signature_view.clone();
                    menu = menu.item(
                        PopupMenuItem::new(signature_label(signature))
                            .checked(signature == selected_signature)
                            .on_click(move |_, _, cx| {
                                view.update(cx, |this, cx| {
                                    this.set_ai_adjustment_time_signature(signature, cx)
                                });
                            }),
                    );
                }
                menu
            });
        let tempo_card = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded(px(CONTROL_RADIUS))
            .bg(col(SURFACE))
            .border_1()
            .border_color(col(BORDER_SOFT))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(col(TEXT_SOFT))
                    .child("速度与小节"),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(col(MUTED))
                    .child(format!(
                        "检测到 {:.1} BPM，{}/{} 拍。修改后会写入导出的 MIDI。",
                        editor.original_bpm,
                        editor.original_time_signature.0,
                        editor.original_time_signature.1
                    )),
            )
            .child(
                div()
                    .h_flex()
                    .w_full()
                    .gap_1()
                    .rounded(px(CONTROL_RADIUS))
                    .bg(col(SURFACE_2))
                    .p(px(3.))
                    .child(
                        div()
                            .flex_1()
                            .child(follow_performance_button.w_full()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .child(fixed_performance_button.w_full()),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(bpm_display)
                    .child(bpm_buttons),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(11.5)).text_color(col(MUTED)).child("拍号"))
                    .child(signature_button),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_size(px(11.5)).text_color(col(MUTED)).child("播放头"))
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(format!("{:.2} s", editor.playhead))
                            .child(
                                Button::new("ai-edit-rewind")
                                    .with_size(Size::Medium)
                                    .label("回到开头")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.restart_ai_adjustment_preview(cx)
                                    })),
                            ),
                    ),
            )
            .child(
                Button::new("ai-edit-reset")
                    .with_size(Size::Medium)
                    .label("恢复默认速度与拍号")
                    .on_click(
                        cx.listener(|this, _, _, cx| this.reset_ai_adjustments(cx)),
                    ),
            );

        let sidebar = div()
            .id("ai-adjustment-sidebar")
            .w(px(300.))
            .flex()
            .flex_col()
            .gap_2()
            .flex_shrink_0()
            .min_h_0()
            .overflow_y_scroll()
            .child(instrument_card)
            .child(tempo_card);
        let roll = div()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .rounded(px(CONTROL_RADIUS))
            .border_1()
            .border_color(col(EDITOR_GRID))
            .bg(col(EDITOR_BG))
            .overflow_hidden()
            .child(keyboard)
            .child(plot);
        let footer = div()
            .h_flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .text_size(px(10.5))
                    .text_color(col(MUTED))
                    .child(format!(
                        "草稿：{} · {} 个音符 · {} 音轨",
                        draft_name,
                        midi.total_notes,
                        midi.tracks.len()
                    )),
            );

        div()
            .flex()
            .flex_1()
            .min_h_0()
            .flex_col()
            .gap_2()
            .rounded(px(CARD_RADIUS))
            .bg(col(SURFACE))
            .border_1()
            .border_color(col(BORDER_SOFT))
            .p_3()
            .child(toolbar)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(roll)
                    .child(sidebar),
            )
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::{encode_adjusted_midi, looks_like_ai_export, track_color};
    use crate::core::midi::{MidiFile, MidiTrack, RawNote};
    use std::collections::HashSet;

    #[test]
    fn adjustment_rewrites_tempo_signature_and_note_duration() {
        let midi = MidiFile {
            name: "draft (AI).mid".to_string(),
            path: None,
            format: 1,
            division: 480,
            length: 1.0,
            bpm: 120.0,
            time_signature: (4, 4),
            tracks: vec![
                MidiTrack {
                    name: "Melody".to_string(),
                    note_count: 1,
                    channels: vec![0],
                    min_pitch: Some(60),
                    max_pitch: Some(60),
                },
                MidiTrack {
                    name: "Accompaniment".to_string(),
                    note_count: 1,
                    channels: vec![1],
                    min_pitch: Some(48),
                    max_pitch: Some(48),
                },
            ],
            notes_by_track: vec![
                vec![RawNote {
                    start_s: 0.0,
                    duration: 0.5,
                    pitch: 60,
                    track_index: 0,
                    channel: 0,
                    velocity: 96,
                    program: 0,
                }],
                vec![RawNote {
                    start_s: 0.5,
                    duration: 0.5,
                    pitch: 48,
                    track_index: 1,
                    channel: 1,
                    velocity: 80,
                    program: 0,
                }],
            ],
            total_notes: 2,
        };

        let bytes = encode_adjusted_midi(&midi, 90.0, (3, 4));
        let adjusted = MidiFile::from_bytes(&bytes, "adjusted (AI).mid".to_string())
            .expect("adjusted MIDI should parse");
        assert_eq!(adjusted.tracks.len(), 2);
        assert_eq!(adjusted.tracks[0].name, "Melody");
        assert_eq!(adjusted.tracks[1].name, "Accompaniment");
        assert_eq!(adjusted.time_signature, (3, 4));
        assert!((adjusted.bpm - 90.0).abs() < 0.01);
        assert!((adjusted.length - 1.0 * 120.0 / 90.0).abs() < 0.01);
        assert!((adjusted.notes_by_track[0][0].duration - 0.5 * 120.0 / 90.0).abs() < 0.01);
        assert_eq!(adjusted.notes_by_track[1][0].pitch, 48);
    }

    #[test]
    fn unique_track_colors_and_empty_track_cleanup() {
        for total in 1..=24 {
            let colors: HashSet<u32> = (0..total)
                .map(|index| track_color(index, total))
                .collect();
            assert_eq!(colors.len(), total, "duplicate color for {total} tracks");
        }

        let note = |track_index, channel| RawNote {
            start_s: 0.0,
            duration: 0.5,
            pitch: 60,
            track_index,
            channel,
            velocity: 90,
            program: 0,
        };
        let mut midi = MidiFile {
            name: "draft (AI).mid".to_string(),
            path: None,
            format: 1,
            division: 480,
            length: 1.0,
            bpm: 120.0,
            time_signature: (4, 4),
            tracks: vec![
                MidiTrack::default(),
                MidiTrack {
                    name: "acoustic piano".to_string(),
                    note_count: 2,
                    channels: vec![0],
                    min_pitch: Some(60),
                    max_pitch: Some(60),
                },
            ],
            notes_by_track: vec![vec![], vec![note(1, 0), note(1, 0)]],
            total_notes: 0,
        };

        assert_eq!(midi.remove_empty_tracks(), 1);
        assert_eq!(midi.tracks.len(), 1);
        assert_eq!(midi.tracks[0].name, "acoustic piano");
        assert_eq!(midi.total_notes, 2);
        assert!(midi.notes_by_track[0]
            .iter()
            .all(|note| note.track_index == 0));
    }

    #[test]
    fn canonical_ai_export_is_recognized_for_legacy_backfill() {
        let midi = MidiFile {
            name: "draft (AI).mid".to_string(),
            path: None,
            format: 1,
            division: 480,
            length: 0.5,
            bpm: 120.0,
            time_signature: (4, 4),
            tracks: vec![MidiTrack {
                name: "acoustic piano".to_string(),
                note_count: 1,
                channels: vec![0],
                min_pitch: Some(60),
                max_pitch: Some(60),
            }],
            notes_by_track: vec![vec![RawNote {
                start_s: 0.0,
                duration: 0.5,
                pitch: 60,
                track_index: 0,
                channel: 0,
                velocity: 96,
                program: 0,
            }]],
            total_notes: 1,
        };
        let exported = encode_adjusted_midi(&midi, 120.0, (4, 4));
        assert!(looks_like_ai_export(&exported, "renamed by user.mid"));

        // An ordinary Format 0 MIDI (not written by the AI editor) must not be
        // relabeled as AI-generated by the legacy backfill heuristic.
        let ordinary: &[u8] = &[
            0x4D, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0, 0x4D, 0x54, 0x72,
            0x6B, 0, 0, 0, 20, 0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, 0x00, 0x90, 60, 100,
            0x83, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00,
        ];
        assert!(!looks_like_ai_export(ordinary, "manual.mid"));
    }
}
