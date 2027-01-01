//! 将解析后的音符规划成可精确调度的键盘事件。
//!
//! 保留原版的几项关键语义：八度智能移调（高斯中心加权 + 最高音保护）、
//! 多通道独立音轨/目标窗口、同物理键冲突消解、和弦分解。

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use super::keymap::{KeyMap, KeyMapping};
use super::midi::{MidiFile, RawNote};

/// 最多支持 8 个独立通道；默认界面只显示 1 个，可通过「添加通道」逐个展开。
pub const CHANNEL_COUNT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowTarget {
    pub title: String,
    pub pid: u32,
    pub process: String,
    /// 运行时窗口句柄，不写进配置文件。
    #[serde(skip)]
    pub hwnd: isize,
}

impl WindowTarget {
    pub fn new(hwnd: isize, title: impl Into<String>, pid: u32, process: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            pid,
            process: process.into(),
            hwnd,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelConfig {
    pub enabled: bool,
    pub window: Option<WindowTarget>,
    /// `None` 表示全部音轨；`Some(i)` 表示仅选择音轨 i（零基）。
    pub track: Option<usize>,
    /// 手动半音移调，与自动移调可以叠加。
    pub transpose: i32,
    /// 智能八度移调。占位为 0 时按八度寻找最贴近音域中心的结果；不会改变和弦性质。
    pub auto_transpose: bool,
}

impl Default for ChannelConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            window: None,
            track: None,
            transpose: 0,
            auto_transpose: true,
        }
    }
}

impl ChannelConfig {
    pub fn default_channels() -> Vec<Self> {
        (0..CHANNEL_COUNT)
            .map(|index| Self {
                enabled: index == 0,
                ..Self::default()
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaybackOptions {
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub decompose: bool,
}

impl Default for PlaybackOptions {
    fn default() -> Self {
        Self {
            min_pitch: 48,
            max_pitch: 84,
            decompose: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlannedEvent {
    pub time: f64,
    pub is_on: bool,
    pub mapping: KeyMapping,
    /// `0` 表示全局 SendInput；其余为 PostMessage 的目标 HWND。
    pub target_hwnd: isize,
}

#[derive(Clone, Debug, Default)]
pub struct PlanReport {
    pub events: Vec<PlannedEvent>,
    /// 最终生成的音符数量（每个音符对应 On / Off 两个事件）。
    pub note_count: usize,
    pub dropped_unmapped: usize,
    pub dropped_out_of_range: usize,
    pub dropped_unresolved_target: usize,
    pub raw_candidates: usize,
    pub global_shift: i32,
    pub track_shifts: Vec<i32>,
}

impl PlanReport {
    pub fn duration_hint(&self) -> f64 {
        self.events.iter().map(|event| event.time).fold(0.0, f64::max)
    }
}

#[derive(Clone, Debug)]
struct TempNote {
    start: f64,
    end: f64,
    mapping: KeyMapping,
    target_hwnd: isize,
    pitch: i32,
    track_index: usize,
    order: usize,
}

pub fn plan_events(
    midi: &MidiFile,
    keymap: &KeyMap,
    channels: &[ChannelConfig],
    options: &PlaybackOptions,
) -> PlanReport {
    let (min_pitch, max_pitch) = (
        options.min_pitch.min(options.max_pitch),
        options.max_pitch.max(options.min_pitch),
    );
    let active: Vec<&ChannelConfig> = channels.iter().filter(|channel| channel.enabled).collect();
    if active.is_empty() || keymap.is_empty() {
        return PlanReport::default();
    }
    let all_notes = midi.notes_sorted();
    if all_notes.is_empty() {
        return PlanReport::default();
    }

    let (track_hists, global_hist) = build_histograms(midi, &all_notes);
    let is_full_range = min_pitch == 0 && max_pitch == 127;
    let has_specific_track = active.iter().any(|channel| channel.track.is_some());
    let has_global = active.iter().any(|channel| channel.track.is_none());
    let track_shifts: Vec<i32> = if has_specific_track && !is_full_range {
        track_hists
            .iter()
            .map(|hist| compute_best_shift(hist, min_pitch, max_pitch))
            .collect()
    } else {
        vec![0; midi.tracks.len()]
    };
    let global_shift = if has_global && !is_full_range {
        compute_best_shift(&global_hist, min_pitch, max_pitch)
    } else {
        0
    };

    let mut report = PlanReport {
        global_shift,
        track_shifts: track_shifts.clone(),
        ..PlanReport::default()
    };
    let mut notes = Vec::new();
    let mut order = 0usize;

    for raw in &all_notes {
        for channel in &active {
            if let Some(track) = channel.track {
                if raw.track_index != track {
                    continue;
                }
            } else if raw.channel == 9 {
                // “全部音轨”模式跳过第 10 通道（零基 9）打击乐，避免把鼓点映射成旋律键。
                continue;
            }
            if raw.duration <= 0.0 {
                continue;
            }
            report.raw_candidates += 1;

            let mut transpose = channel.transpose;
            let mut pitch = raw.pitch as i32 + transpose;
            if channel.auto_transpose {
                transpose += if channel.track.is_some() {
                    track_shifts.get(raw.track_index).copied().unwrap_or(0)
                } else {
                    global_shift
                };
                pitch = raw.pitch as i32 + transpose;
                pitch = clamp_pitch_smart(pitch, min_pitch as i32, max_pitch as i32);
            }
            if !(0..=127).contains(&pitch) {
                report.dropped_out_of_range += 1;
                continue;
            }
            let Some(mapping) = keymap.get(pitch as u8) else {
                report.dropped_unmapped += 1;
                continue;
            };
            if let Some(window) = &channel.window {
                if window.hwnd == 0 {
                    report.dropped_unresolved_target += 1;
                    continue;
                }
            }
            let target_hwnd = channel.window.as_ref().map(|w| w.hwnd).unwrap_or(0);
            notes.push(TempNote {
                start: raw.start_s,
                end: raw.start_s + raw.duration,
                mapping,
                target_hwnd,
                pitch,
                track_index: raw.track_index,
                order,
            });
            order += 1;
        }
    }

    if notes.is_empty() {
        return report;
    }

    notes.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.track_index.cmp(&b.track_index))
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.mapping.vk.cmp(&b.mapping.vk))
            .then_with(|| a.target_hwnd.cmp(&b.target_hwnd))
            .then_with(|| a.order.cmp(&b.order))
    });

    // ── 同一物理键冲突消解（按目标窗口 + VK 分组）
    // 同一键不能重叠：重叠部分截断为 legato；完全重复的音符直接丢弃。
    let mut active_notes: HashMap<(isize, u16), usize> = HashMap::new();
    for index in 0..notes.len() {
        if notes[index].mapping.vk == 0 || notes[index].end <= notes[index].start {
            continue;
        }
        let key = (notes[index].target_hwnd, notes[index].mapping.vk);
        if let Some(&prev_index) = active_notes.get(&key) {
            let (left, right) = if prev_index < index {
                let (before, after) = notes.split_at_mut(index);
                (&mut before[prev_index], &mut after[0])
            } else {
                continue;
            };
            resolve_conflict(left, right);
        }
        if notes[index].end <= notes[index].start {
            continue;
        }
        active_notes.insert(key, index);
    }

    // ── 和弦分解（普通模式下是琶音 / 单音化）
    let valid_notes: Vec<TempNote> = notes
        .into_iter()
        .filter(|note| note.end > note.start && note.mapping.vk != 0)
        .collect();
    let final_notes = if options.decompose {
        decompose_chords(valid_notes)
    } else {
        valid_notes
    };

    let mut events = Vec::with_capacity(final_notes.len() * 2);
    for note in &final_notes {
        if note.end <= note.start {
            continue;
        }
        events.push(PlannedEvent {
            time: note.start,
            is_on: true,
            mapping: note.mapping,
            target_hwnd: note.target_hwnd,
        });
        events.push(PlannedEvent {
            time: note.end,
            is_on: false,
            mapping: note.mapping,
            target_hwnd: note.target_hwnd,
        });
    }
    events.sort_by(|a, b| {
        a.time
            .total_cmp(&b.time)
            // 同一时刻先 Note Off 再 Note On，保证完美 legato。
            .then_with(|| a.is_on.cmp(&b.is_on))
            .then_with(|| a.target_hwnd.cmp(&b.target_hwnd))
            .then_with(|| a.mapping.vk.cmp(&b.mapping.vk))
    });
    report.note_count = events.len() / 2;
    report.events = events;
    report
}

fn resolve_conflict(prev: &mut TempNote, curr: &mut TempNote) {
    let same_start = (prev.start - curr.start).abs() < 1e-5;
    let same_len = ((prev.end - prev.start) - (curr.end - curr.start)).abs() < 1e-5;
    if same_start && same_len {
        // 完全重复（常见于多通道选择了同一音轨）：只保留一份。
        curr.end = curr.start - 1.0;
        return;
    }
    if curr.start < prev.start {
        curr.start = prev.start;
    }
    if prev.end > curr.end {
        curr.end = prev.end;
    }
    if prev.end > curr.start {
        prev.end = curr.start;
    }
}

fn decompose_chords(notes: Vec<TempNote>) -> Vec<TempNote> {
    const CHORD_THRESHOLD: f64 = 0.03;
    const STAGGER: f64 = 0.05;
    let mut groups: BTreeMap<isize, Vec<TempNote>> = BTreeMap::new();
    for note in notes {
        groups.entry(note.target_hwnd).or_default().push(note);
    }
    let mut result = Vec::new();
    for (_, mut group) in groups {
        group.sort_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then_with(|| a.pitch.cmp(&b.pitch))
                .then_with(|| a.order.cmp(&b.order))
        });
        let mut i = 0usize;
        while i < group.len() {
            let mut j = i + 1;
            while j < group.len()
                && (group[j].start - group[i].start) < CHORD_THRESHOLD
                && group[j].mapping.vk != group[i].mapping.vk
            {
                j += 1;
            }
            if j - i > 1 {
                group[i..j].sort_by(|a, b| a.pitch.cmp(&b.pitch).then_with(|| a.order.cmp(&b.order)));
                for k in 1..(j - i) {
                    let shift = k as f64 * STAGGER;
                    group[i + k].start += shift;
                    group[i + k].end += shift;
                }
            }
            i = j;
        }
        group.sort_by(|a, b| {
            a.start
                .total_cmp(&b.start)
                .then_with(|| a.pitch.cmp(&b.pitch))
                .then_with(|| a.order.cmp(&b.order))
        });
        for k in 0..group.len().saturating_sub(1) {
            let next_start = group[k + 1].start;
            if group[k].end > next_start {
                group[k].end = next_start;
            }
        }
        result.extend(group.into_iter().filter(|note| note.end > note.start));
    }
    result.sort_by(|a, b| {
        a.start
            .total_cmp(&b.start)
            .then_with(|| a.target_hwnd.cmp(&b.target_hwnd))
            .then_with(|| a.pitch.cmp(&b.pitch))
            .then_with(|| a.order.cmp(&b.order))
    });
    result
}

fn clamp_pitch_smart(mut pitch: i32, min_pitch: i32, max_pitch: i32) -> i32 {
    while pitch < min_pitch {
        pitch += 12;
    }
    while pitch > max_pitch {
        pitch -= 12;
    }
    pitch.clamp(min_pitch, max_pitch)
}

fn compute_best_shift(hist: &[f64; 128], min_pitch: u8, max_pitch: u8) -> i32 {
    if min_pitch == 0 && max_pitch == 127 {
        return 0;
    }
    let center = (min_pitch as f64 + max_pitch as f64) / 2.0;
    let half_range = ((max_pitch as f64 - min_pitch as f64) / 2.0).max(1.0);
    let sigma = half_range * 0.4;
    let mut best_score = -1.0f64;
    let mut best_octave = 0i32;
    for octave in -4i32..=4 {
        let shift = octave * 12;
        let low = (min_pitch as i32 - shift).max(0);
        let high = (max_pitch as i32 - shift).min(127);
        let mut score = 0.0f64;
        if low <= high {
            for pitch in low..=high {
                let weight = hist[pitch as usize];
                if weight > 0.0 {
                    let mapped = (pitch + shift) as f64;
                    let distance = (mapped - center).abs();
                    score += weight * (-0.5 * (distance / sigma).powi(2)).exp();
                }
            }
        }
        let better = score > best_score + 1e-12
            || ((score - best_score).abs() <= 1e-12 && octave.abs() < best_octave.abs());
        if better {
            best_score = score;
            best_octave = octave;
        }
    }
    best_octave * 12
}

fn build_histograms(midi: &MidiFile, notes: &[RawNote]) -> (Vec<[f64; 128]>, [f64; 128]) {
    let mut track_hists = vec![[0.0f64; 128]; midi.tracks.len()];
    let mut global_hist = [0.0f64; 128];
    for note in notes {
        let pitch = note.pitch as usize;
        if pitch >= 128 || note.duration <= 0.0 {
            continue;
        }
        let weight = note.duration.sqrt() * note.velocity as f64;
        if note.track_index < track_hists.len() {
            track_hists[note.track_index][pitch] += weight;
        }
        // 全局直方图排除打击乐、Bass（33..=40）与低音提琴（43）。
        if note.channel != 9 && note.program != 43 && !(33..=40).contains(&note.program) {
            global_hist[pitch] += weight;
        }
    }
    for hist in &mut track_hists {
        apply_high_note_boost(hist);
    }
    apply_high_note_boost(&mut global_hist);
    (track_hists, global_hist)
}

fn apply_high_note_boost(hist: &mut [f64; 128]) {
    const BASE_BOOST: f64 = 1.2;
    const STEP_DECAY: f64 = 0.1;
    const MIN_DEPTH: i32 = 4;
    const DEPTH_PERCENT: f64 = 15.0;

    let Some(highest) = (0..128).rev().find(|&pitch| hist[pitch] > 0.0) else {
        return;
    };
    let lowest = (0..=highest)
        .find(|&pitch| hist[pitch] > 0.0)
        .unwrap_or(highest);
    let range = (highest - lowest) as f64;
    let skew = compute_skewness(hist, lowest as i32, highest as i32);
    let skew_adjust = 1.0 + (-skew * 0.12).clamp(-0.3, 0.5);
    let depth = ((range * DEPTH_PERCENT / 100.0 * skew_adjust) as i32).max(MIN_DEPTH);
    let base_boost = 1.0 + (BASE_BOOST - 1.0) * skew_adjust;
    let start = (highest as i32 - depth + 1).max(0) as usize;
    for pitch in start..=highest {
        if hist[pitch] > 0.0 {
            let distance = (highest - pitch) as f64;
            let boost = base_boost - STEP_DECAY * distance;
            if boost > 1.0 {
                hist[pitch] *= boost;
            }
        }
    }
}

fn compute_skewness(hist: &[f64; 128], low: i32, high: i32) -> f64 {
    let mut sum_w = 0.0f64;
    let mut sum_pw = 0.0f64;
    for pitch in low..=high {
        let weight = hist[pitch as usize];
        if weight > 0.0 {
            sum_w += weight;
            sum_pw += pitch as f64 * weight;
        }
    }
    if sum_w < 1e-10 {
        return 0.0;
    }
    let mean = sum_pw / sum_w;
    let mut variance = 0.0;
    let mut third = 0.0;
    for pitch in low..=high {
        let weight = hist[pitch as usize];
        if weight > 0.0 {
            let d = pitch as f64 - mean;
            variance += d * d * weight;
            third += d * d * d * weight;
        }
    }
    variance /= sum_w;
    if variance < 1e-10 {
        return 0.0;
    }
    let sigma = variance.sqrt();
    (third / sum_w) / (sigma * sigma * sigma)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::midi::MidiTrack;

    fn midi_with_tracks(notes_by_track: Vec<Vec<(f64, f64, u8, u8, u8, u8)>>) -> MidiFile {
        let mut tracks = Vec::new();
        let mut all = Vec::new();
        let mut total = 0;
        let mut length = 0.0f64;
        for (track_index, notes) in notes_by_track.into_iter().enumerate() {
            let mut out = Vec::new();
            for (start_s, duration, pitch, channel, velocity, program) in notes {
                length = length.max(start_s + duration);
                out.push(RawNote {
                    start_s,
                    duration,
                    pitch,
                    track_index,
                    channel,
                    velocity,
                    program,
                });
            }
            total += out.len();
            tracks.push(MidiTrack {
                name: String::new(),
                note_count: out.len(),
                ..MidiTrack::default()
            });
            all.push(out);
        }
        MidiFile {
            name: "test.mid".into(),
            path: None,
            format: 1,
            division: 480,
            length,
            bpm: 120.0,
            time_signature: (4, 4),
            tracks,
            notes_by_track: all,
            total_notes: total,
        }
    }

    fn on_notes(report: &PlanReport) -> Vec<PlannedEvent> {
        report
            .events
            .iter()
            .copied()
            .filter(|e| e.is_on)
            .collect()
    }

    #[test]
    fn smart_transpose_moves_octave_into_centered_range() {
        let midi = midi_with_tracks(vec![vec![
            (0.0, 0.2, 48, 0, 100, 0),
            (0.2, 0.2, 50, 0, 100, 0),
            (0.4, 0.2, 52, 0, 100, 0),
        ]]);
        let channels = ChannelConfig::default_channels();
        let options = PlaybackOptions {
            min_pitch: 60,
            max_pitch: 72,
            decompose: false,
        };
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &options);
        assert_eq!(report.global_shift, 12);
        assert_eq!(report.note_count, 3);
        let ons = on_notes(&report);
        assert_eq!(ons[0].mapping.vk, b'Q' as u16);
        assert_eq!(ons[1].mapping.vk, b'W' as u16);
        assert_eq!(ons[2].mapping.vk, b'E' as u16);
    }

    #[test]
    fn manual_transpose_and_yys_modifiers() {
        let midi = midi_with_tracks(vec![vec![(0.0, 0.2, 60, 0, 100, 0)]]);
        let mut channels = ChannelConfig::default_channels();
        channels[0].auto_transpose = false;
        channels[0].transpose = 1;
        let report = plan_events(
            &midi,
            &KeyMap::yys(),
            &channels,
            &PlaybackOptions::default(),
        );
        assert_eq!(report.note_count, 1);
        let on = on_notes(&report)[0];
        assert_eq!(on.mapping.vk, b'A' as u16);
        assert_eq!(on.mapping.modifiers, crate::core::keymap::MOD_SHIFT);
    }

    #[test]
    fn all_tracks_skips_percussion_and_all_disabled_is_silent() {
        let midi = midi_with_tracks(vec![vec![
            (0.0, 0.2, 60, 0, 100, 0),
            (0.0, 0.2, 62, 9, 100, 0),
        ]]);
        let channels = ChannelConfig::default_channels();
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &PlaybackOptions::default());
        assert_eq!(report.note_count, 1);
        let disabled = vec![ChannelConfig::default(); 8];
        assert_eq!(
            plan_events(&midi, &KeyMap::ff14(), &disabled, &PlaybackOptions::default()).note_count,
            0
        );
    }

    #[test]
    fn conflicts_truncate_overlap_and_drop_duplicates() {
        let midi = midi_with_tracks(vec![vec![
            (0.0, 1.0, 60, 0, 100, 0),
            (0.0, 1.0, 60, 0, 100, 0),
            (0.5, 1.0, 60, 0, 100, 0),
        ]]);
        let channels = ChannelConfig::default_channels();
        let mut options = PlaybackOptions::default();
        options.min_pitch = 0;
        options.max_pitch = 127;
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &options);
        assert_eq!(report.note_count, 2);
        let offs: Vec<f64> = report
            .events
            .iter()
            .filter(|e| !e.is_on)
            .map(|e| e.time)
            .collect();
        assert_eq!(offs[0], 0.5); // 第一个音被第二个音截断
        assert_eq!(offs[1], 1.5);
        // 同一时刻先 Off 后 On。
        let at_half: Vec<bool> = report
            .events
            .iter()
            .filter(|e| (e.time - 0.5).abs() < 1e-9)
            .map(|e| e.is_on)
            .collect();
        assert_eq!(at_half, vec![false, true]);
    }

    #[test]
    fn chord_decompose_staggers_ascending_and_enforces_monophony() {
        let midi = midi_with_tracks(vec![vec![
            (0.0, 0.5, 60, 0, 100, 0),
            (0.0, 0.5, 64, 0, 100, 0),
            (0.0, 0.5, 67, 0, 100, 0),
        ]]);
        let mut channels = ChannelConfig::default_channels();
        channels[0].auto_transpose = false;
        let mut options = PlaybackOptions::default();
        options.decompose = true;
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &options);
        let ons = on_notes(&report);
        assert_eq!(ons.len(), 3);
        assert_eq!(ons[0].mapping.vk, b'Q' as u16); // 60(C4) → Q
        assert_eq!(ons[1].mapping.vk, b'E' as u16); // 64(E4) → E
        assert_eq!(ons[2].mapping.vk, b'T' as u16); // 67(G4) → T
        assert!((ons[1].time - 0.05).abs() < 1e-9);
        assert!((ons[2].time - 0.10).abs() < 1e-9);
        // 单音化：每个 On 都由前一个音的 Off 先结束（同一时刻 Off 排在 On 前）。
        let offs: Vec<f64> = report
            .events
            .iter()
            .filter(|event| !event.is_on)
            .map(|event| event.time)
            .collect();
        assert_eq!(offs.len(), 3);
        assert!((offs[0] - 0.05).abs() < 1e-9);
        assert!((offs[1] - 0.10).abs() < 1e-9);
        for pair in report.events.windows(2) {
            assert!(pair[0].time <= pair[1].time);
        }
    }

    #[test]
    fn specific_track_can_play_percussion_and_target_unresolved_is_dropped() {
        let midi = midi_with_tracks(vec![
            vec![(0.0, 0.2, 60, 0, 100, 0)],
            vec![(0.0, 0.2, 62, 0, 100, 0)],
        ]);
        let mut channels = vec![ChannelConfig::default(); 8];
        channels[0].enabled = true;
        channels[0].track = Some(1);
        channels[0].auto_transpose = false;
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &PlaybackOptions::default());
        assert_eq!(report.note_count, 1);
        assert_eq!(on_notes(&report)[0].mapping.vk, b'W' as u16);

        channels[0].window = Some(WindowTarget::new(0, "Game", 123, "game.exe"));
        let report = plan_events(&midi, &KeyMap::ff14(), &channels, &PlaybackOptions::default());
        assert_eq!(report.note_count, 0);
        assert_eq!(report.dropped_unresolved_target, 1);
    }
}
