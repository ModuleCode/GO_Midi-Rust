//! 标准 MIDI 文件（SMF Format 0 / 1）解析。
//!
//! 解析与播放解耦：这里只读取文件并生成以秒为单位、按音轨分组的音符。
//! 支持变速（任意数量的 Set Tempo）、拍号、SMPTE 时基、running status 与同音重叠。

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};

use super::util::decode_text_bytes;

pub const DEFAULT_TEMPO_US: u32 = 500_000;

#[derive(Clone, Debug, Default)]
pub struct RawNote {
    pub start_s: f64,
    pub duration: f64,
    /// MIDI 音高 0..=127。
    pub pitch: u8,
    pub track_index: usize,
    /// 零基 MIDI 通道（0..=15），通道 9 即通常所说的“第 10 通道”打击乐。
    pub channel: u8,
    pub velocity: u8,
    pub program: u8,
}

impl RawNote {
    pub fn end_s(&self) -> f64 {
        self.start_s + self.duration
    }
}

#[derive(Clone, Debug, Default)]
pub struct MidiTrack {
    pub name: String,
    pub note_count: usize,
    /// 该轨道使用到的零基通道，升序、去重。
    pub channels: Vec<u8>,
    pub min_pitch: Option<u8>,
    pub max_pitch: Option<u8>,
}

impl MidiTrack {
    pub fn display_name(&self, index: usize) -> String {
        if self.name.trim().is_empty() {
            format!("音轨 {}", index + 1)
        } else {
            self.name.trim().to_owned()
        }
    }
}

struct TempoSegment {
    tick: u64,
    start_s: f64,
    tempo_us: u32,
}

struct TempoMap {
    segs: Vec<TempoSegment>,
    /// 0 表示使用 PPQN；否则为 SMPTE 每秒 tick 数。
    smpte_ticks_per_second: f64,
    ppqn: f64,
}

impl TempoMap {
    fn new(division: u16, mut events: Vec<(u64, u32)>) -> Self {
        let ppqn = if division & 0x8000 == 0 {
            (division & 0x7FFF).max(1) as f64
        } else {
            0.0
        };
        let smpte_ticks_per_second = if division & 0x8000 != 0 {
            let fps = -((division >> 8) as u8 as i8) as f64;
            let fps = if fps <= 0.0 {
                30.0
            } else if (fps - 29.0).abs() < 0.1 {
                29.97
            } else {
                fps
            };
            fps * (division & 0xFF).max(1) as f64
        } else {
            0.0
        };

        events.sort_by_key(|event| event.0);
        let mut segs = vec![TempoSegment {
            tick: 0,
            start_s: 0.0,
            tempo_us: DEFAULT_TEMPO_US,
        }];
        if ppqn > 0.0 {
            for (tick, tempo) in events {
                let tempo = tempo.clamp(1_000, 100_000_000);
                let last = segs.last().expect("tempo map always has a tick-zero segment");
                if tick == last.tick {
                    segs.last_mut().expect("segment exists").tempo_us = tempo;
                } else {
                    let start_s = last.start_s
                        + (tick - last.tick) as f64 * last.tempo_us as f64 / 1_000_000.0 / ppqn;
                    segs.push(TempoSegment {
                        tick,
                        start_s,
                        tempo_us: tempo,
                    });
                }
            }
        }
        Self {
            segs,
            smpte_ticks_per_second,
            ppqn,
        }
    }

    fn tick_to_seconds(&self, tick: u64) -> f64 {
        if self.ppqn <= 0.0 {
            return tick as f64 / self.smpte_ticks_per_second.max(1.0);
        }
        let index = self.segs.partition_point(|seg| seg.tick <= tick);
        let seg = &self.segs[index.saturating_sub(1)];
        seg.start_s
            + (tick.saturating_sub(seg.tick)) as f64 * seg.tempo_us as f64 / 1_000_000.0
                / self.ppqn
    }

    fn initial_bpm(&self) -> f64 {
        60_000_000.0 / self.segs.first().map(|s| s.tempo_us).unwrap_or(DEFAULT_TEMPO_US) as f64
    }
}

#[derive(Clone, Debug)]
pub struct MidiFile {
    pub name: String,
    pub path: Option<PathBuf>,
    pub format: u16,
    pub division: u16,
    pub length: f64,
    pub bpm: f64,
    pub time_signature: (u8, u32),
    pub tracks: Vec<MidiTrack>,
    pub notes_by_track: Vec<Vec<RawNote>>,
    pub total_notes: usize,
}

impl MidiFile {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let data = std::fs::read(path)
            .with_context(|| format!("无法读取 MIDI 文件：{}", path.display()))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("未命名 MIDI")
            .to_owned();
        let mut file = Self::from_bytes(&data, name).with_context(|| path.display().to_string())?;
        file.path = Some(path.to_path_buf());
        Ok(file)
    }

    pub fn from_bytes(data: &[u8], name: impl Into<String>) -> Result<Self> {
        if data.len() < 14 {
            bail!("无效的 MIDI 文件：文件太小");
        }
        if &data[0..4] != b"MThd" {
            bail!("无效的 MIDI 文件：缺少 MThd 文件头");
        }
        let header_len = be_u32(data, 4)? as usize;
        if header_len < 6 || 8 + header_len > data.len() {
            bail!("无效的 MIDI 文件头长度：{header_len}");
        }
        let format = be_u16(data, 8)?;
        let track_count = be_u16(data, 10)? as usize;
        let division = be_u16(data, 12)?;
        if format > 1 {
            bail!("暂不支持 MIDI Format {format}，请使用 Format 0 或 1");
        }
        if track_count == 0 {
            bail!("MIDI 文件不包含音轨");
        }

        let mut parsed_tracks = Vec::with_capacity(track_count);
        let mut tempo_events: Vec<(u64, u32)> = Vec::new();
        let mut time_signatures: Vec<(u64, (u8, u32))> = Vec::new();
        let mut pos = 8 + header_len;
        let mut last_tick_global = 0u64;

        for track_index in 0..track_count {
            // 允许 RIFF / 自定义块夹在 MTrk 之间，按块长度跳过。
            loop {
                if pos + 8 > data.len() {
                    if parsed_tracks.is_empty() {
                        bail!("MIDI 文件缺少音轨数据");
                    }
                    break;
                }
                if &data[pos..pos + 4] == b"MTrk" {
                    break;
                }
                let skip = be_u32(data, pos + 4)? as usize;
                let next = pos
                    .checked_add(8)
                    .and_then(|p| p.checked_add(skip))
                    .ok_or_else(|| anyhow!("MIDI 块长度溢出"))?;
                if next > data.len() {
                    bail!("无效的 MIDI 块长度");
                }
                pos = next;
            }
            if pos + 8 > data.len() {
                if parsed_tracks.is_empty() {
                    bail!("MIDI 文件缺少音轨块 MTrk");
                }
                break;
            }
            let chunk_len = be_u32(data, pos + 4)? as usize;
            let start = pos + 8;
            let end = start
                .checked_add(chunk_len)
                .ok_or_else(|| anyhow!("MIDI 音轨长度溢出"))?;
            if end > data.len() {
                bail!("音轨 {track_index} 的块长度无效：{chunk_len}");
            }
            let parsed = parse_track(&data[start..end], track_index)?;
            last_tick_global = last_tick_global.max(parsed.last_tick);
            let parsed = {
                let mut parsed = parsed;
                tempo_events.extend(std::mem::take(&mut parsed.tempo_events));
                time_signatures.extend(std::mem::take(&mut parsed.time_signatures));
                parsed
            };
            parsed_tracks.push(parsed);
            pos = end;
        }

        let tempo_map = TempoMap::new(division, tempo_events);
        time_signatures.sort_by_key(|(tick, _)| *tick);
        let time_signature = time_signatures
            .first()
            .map(|(_, signature)| *signature)
            .unwrap_or((4, 4));

        let mut tracks = Vec::with_capacity(parsed_tracks.len());
        let mut notes_by_track = Vec::with_capacity(parsed_tracks.len());
        let mut max_end = 0.0f64;
        let mut total_notes = 0usize;
        for (index, parsed) in parsed_tracks.into_iter().enumerate() {
            let mut notes = Vec::with_capacity(parsed.notes.len());
            let mut channels = std::collections::BTreeSet::new();
            let mut min_pitch: Option<u8> = None;
            let mut max_pitch: Option<u8> = None;
            for note in parsed.notes {
                let start_s = tempo_map.tick_to_seconds(note.start_tick);
                let end_s = tempo_map.tick_to_seconds(note.end_tick).max(start_s);
                max_end = max_end.max(end_s);
                channels.insert(note.channel);
                min_pitch = Some(min_pitch.map_or(note.pitch, |p| p.min(note.pitch)));
                max_pitch = Some(max_pitch.map_or(note.pitch, |p| p.max(note.pitch)));
                notes.push(RawNote {
                    start_s,
                    duration: end_s - start_s,
                    pitch: note.pitch,
                    track_index: index,
                    channel: note.channel,
                    velocity: note.velocity,
                    program: note.program,
                });
            }
            notes.sort_by(|a, b| {
                a.start_s
                    .total_cmp(&b.start_s)
                    .then_with(|| a.pitch.cmp(&b.pitch))
            });
            total_notes += notes.len();
            let name = if parsed.name.trim().is_empty() {
                String::new()
            } else {
                parsed.name.trim().to_owned()
            };
            tracks.push(MidiTrack {
                name,
                note_count: notes.len(),
                channels: channels.into_iter().collect(),
                min_pitch,
                max_pitch,
            });
            notes_by_track.push(notes);
        }

        let length = if max_end > 0.0 {
            max_end
        } else if last_tick_global > 0 {
            tempo_map.tick_to_seconds(last_tick_global)
        } else {
            0.0
        };

        Ok(Self {
            name: name.into(),
            path: None,
            format,
            division,
            length,
            bpm: tempo_map.initial_bpm(),
            time_signature,
            tracks,
            notes_by_track,
            total_notes,
        })
    }

    /// 按开始时间顺序遍历所有轨道的音符。
    pub fn notes_sorted(&self) -> Vec<RawNote> {
        let mut notes: Vec<RawNote> = self
            .notes_by_track
            .iter()
            .flat_map(|track| track.iter().cloned())
            .collect();
        notes.sort_by(|a, b| {
            a.start_s
                .total_cmp(&b.start_s)
                .then_with(|| a.track_index.cmp(&b.track_index))
                .then_with(|| a.pitch.cmp(&b.pitch))
        });
        notes
    }

    /// Remove tracks that contain no playable notes (conductor / empty tracks
    /// produced by transcription models). Keeps `tracks` and `notes_by_track`
    /// aligned, and rewrites each remaining note's track index.
    pub fn remove_empty_tracks(&mut self) -> usize {
        let original = self.notes_by_track.len();
        if original == 0 {
            return 0;
        }
        let mut notes_by_track = Vec::with_capacity(original);
        let mut tracks = Vec::with_capacity(original);
        for index in 0..original {
            let notes = self.notes_by_track[index].clone();
            if notes.is_empty() {
                continue;
            }
            notes_by_track.push(notes);
            tracks.push(self.tracks.get(index).cloned().unwrap_or_default());
        }
        let removed = original - notes_by_track.len();
        if removed == 0 {
            return 0;
        }
        for (index, notes) in notes_by_track.iter_mut().enumerate() {
            for note in notes {
                note.track_index = index;
            }
        }
        self.total_notes = notes_by_track.iter().map(Vec::len).sum();
        self.tracks = tracks;
        self.notes_by_track = notes_by_track;
        removed
    }
}

#[derive(Debug)]
struct ParsedNote {
    start_tick: u64,
    end_tick: u64,
    pitch: u8,
    channel: u8,
    velocity: u8,
    program: u8,
}

#[derive(Debug)]
struct ParsedTrack {
    name: String,
    notes: Vec<ParsedNote>,
    tempo_events: Vec<(u64, u32)>,
    time_signatures: Vec<(u64, (u8, u32))>,
    last_tick: u64,
}

#[derive(Debug)]
struct ActiveNote {
    start_tick: u64,
    pitch: u8,
    channel: u8,
    velocity: u8,
    program: u8,
}

fn parse_track(data: &[u8], _track_index: usize) -> Result<ParsedTrack> {
    let mut pos = 0usize;
    let mut abs_tick = 0u64;
    let mut running_status: Option<u8> = None;
    let mut name = String::new();
    let mut notes = Vec::new();
    let mut tempo_events = Vec::new();
    let mut time_signatures = Vec::new();
    let mut programs = [0u8; 16];
    let mut active: HashMap<(u8, u8), VecDeque<ActiveNote>> = HashMap::new();
    let mut last_tick = 0u64;

    while pos < data.len() {
        let delta = read_vlq(data, &mut pos)?;
        abs_tick = abs_tick.saturating_add(delta as u64);
        if pos >= data.len() {
            break;
        }
        let byte = data[pos];
        let status = if byte >= 0x80 {
            pos += 1;
            if byte < 0xF0 {
                running_status = Some(byte);
            } else {
                running_status = None;
            }
            byte
        } else {
            running_status.ok_or_else(|| anyhow!("MIDI 轨道在 {pos} 字节处缺少 running status"))?
        };

        match status {
            0xFF => {
                let meta_type = read_u8(data, &mut pos)?;
                let length = read_vlq(data, &mut pos)? as usize;
                let end = pos
                    .checked_add(length)
                    .filter(|end| *end <= data.len())
                    .ok_or_else(|| anyhow!("MIDI 元事件长度越界"))?;
                let payload = &data[pos..end];
                pos = end;
                match meta_type {
                    0x2F => {
                        last_tick = last_tick.max(abs_tick);
                        break;
                    }
                    0x03 => name = decode_text_bytes(payload),
                    0x51 if payload.len() == 3 => {
                        let tempo = ((payload[0] as u32) << 16)
                            | ((payload[1] as u32) << 8)
                            | payload[2] as u32;
                        if tempo > 0 {
                            tempo_events.push((abs_tick, tempo));
                        }
                    }
                    0x58 if payload.len() >= 4 => {
                        let numerator = payload[0].max(1);
                        let denominator = 1u32
                            .checked_shl(payload[1] as u32)
                            .unwrap_or(1)
                            .min(1024);
                        time_signatures.push((abs_tick, (numerator, denominator)));
                    }
                    _ => {}
                }
                last_tick = last_tick.max(abs_tick);
            }
            0xF0 | 0xF7 => {
                let length = read_vlq(data, &mut pos)? as usize;
                pos = pos
                    .checked_add(length)
                    .filter(|end| *end <= data.len())
                    .ok_or_else(|| anyhow!("SysEx 事件长度越界"))?;
                last_tick = last_tick.max(abs_tick);
            }
            0xF1..=0xF6 | 0xF8..=0xFE => {
                // 系统公共/实时消息不是 SMF 的常规事件；跳过已知的数据字节数。
                let data_len = match status {
                    0xF2 => 2,
                    0xF1 | 0xF3 => 1,
                    _ => 0,
                };
                pos = pos
                    .checked_add(data_len)
                    .filter(|end| *end <= data.len())
                    .ok_or_else(|| anyhow!("MIDI 系统消息长度越界"))?;
            }
            _ => {
                let event_type = status & 0xF0;
                let channel = status & 0x0F;
                let d1 = read_u8(data, &mut pos)? & 0x7F;
                let data_len = match event_type {
                    0xC0 | 0xD0 => 1,
                    0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 2,
                    _ => bail!("不支持的 MIDI 事件状态字节：0x{status:02X}"),
                };
                let d2 = if data_len == 2 {
                    Some(read_u8(data, &mut pos)? & 0x7F)
                } else {
                    None
                };
                last_tick = last_tick.max(abs_tick);
                match event_type {
                    0x90 if d2.unwrap_or(0) > 0 => {
                        active.entry((channel, d1)).or_default().push_back(ActiveNote {
                            start_tick: abs_tick,
                            pitch: d1,
                            channel,
                            velocity: d2.unwrap_or(0),
                            program: programs[channel as usize],
                        });
                    }
                    0x80 | 0x90 => {
                        if let Some(queue) = active.get_mut(&(channel, d1)) {
                            if let Some(note) = queue.pop_front() {
                                notes.push(parsed_note(note, abs_tick));
                            }
                        }
                    }
                    0xB0 => {
                        // All Notes Off / All Sound Off 在游戏按键回放里同样应释放活动音符，
                        // 否则长音会一直保持到文件结尾。
                        if (d1 == 123 || d1 == 120) && d2 == Some(0) {
                            for ((ch, _pitch), queue) in active.iter_mut() {
                                if *ch == channel {
                                    while let Some(note) = queue.pop_front() {
                                        notes.push(parsed_note(note, abs_tick));
                                    }
                                }
                            }
                        }
                    }
                    0xC0 => programs[channel as usize] = d1,
                    _ => {}
                }
            }
        }
    }

    // 没有 End of Track 或缺少 Note Off 的文件：使用轨道末 tick 安全收尾。
    let closing_tick = last_tick.max(abs_tick);
    let mut pending: Vec<ActiveNote> = active.into_values().flatten().collect();
    pending.sort_by_key(|note| note.start_tick);
    for note in pending {
        notes.push(parsed_note(note, closing_tick));
    }
    notes.sort_by_key(|note| (note.start_tick, note.pitch, note.channel));

    Ok(ParsedTrack {
        name,
        notes,
        tempo_events,
        time_signatures,
        last_tick: closing_tick,
    })
}

fn parsed_note(note: ActiveNote, end_tick: u64) -> ParsedNote {
    ParsedNote {
        start_tick: note.start_tick,
        end_tick: end_tick.max(note.start_tick),
        pitch: note.pitch,
        channel: note.channel,
        velocity: note.velocity,
        program: note.program,
    }
}

fn read_u8(data: &[u8], pos: &mut usize) -> Result<u8> {
    let byte = data
        .get(*pos)
        .copied()
        .ok_or_else(|| anyhow!("MIDI 数据意外结束"))?;
    *pos += 1;
    Ok(byte)
}

fn read_vlq(data: &[u8], pos: &mut usize) -> Result<u32> {
    let mut value = 0u32;
    for _ in 0..4 {
        let byte = read_u8(data, pos)?;
        value = (value << 7) | (byte & 0x7F) as u32;
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    bail!("MIDI 变长数值过长")
}

fn be_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| anyhow!("MIDI 数据意外结束"))?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn be_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| anyhow!("MIDI 数据意外结束"))?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vlq(mut value: u32) -> Vec<u8> {
        let mut buffer = vec![(value & 0x7F) as u8];
        value >>= 7;
        while value > 0 {
            buffer.push(((value & 0x7F) as u8) | 0x80);
            value >>= 7;
        }
        buffer.reverse();
        buffer
    }

    fn track(events: &[u8]) -> Vec<u8> {
        let mut out = b"MTrk".to_vec();
        out.extend_from_slice(&(events.len() as u32).to_be_bytes());
        out.extend_from_slice(events);
        out
    }

    fn file(tracks: &[Vec<u8>], division: u16) -> Vec<u8> {
        let mut out = b"MThd".to_vec();
        out.extend_from_slice(&6u32.to_be_bytes());
        out.extend_from_slice(&1u16.to_be_bytes());
        out.extend_from_slice(&(tracks.len() as u16).to_be_bytes());
        out.extend_from_slice(&division.to_be_bytes());
        for track in tracks {
            out.extend_from_slice(track);
        }
        out
    }

    #[test]
    fn parses_format_one_with_tempo_change_and_track_name() {
        let mut tempo = vec![0x00, 0xFF, 0x03, 0x05];
        tempo.extend_from_slice("Piano".as_bytes());
        tempo.extend_from_slice(&[0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20]); // 120 BPM
        tempo.extend_from_slice(&[0x83, 0x60, 0xFF, 0x51, 0x03, 0x0F, 0x42, 0x40]); // 60 BPM at tick 480
        tempo.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

        let mut notes = vec![0x00, 0x90, 60, 100];
        notes.extend_from_slice(&[0x83, 0x60, 0x80, 60, 0]); // delta 480：120BPM 下为 0.5s
        notes.extend_from_slice(&[0x00, 0x90, 64, 100]);
        notes.extend_from_slice(&[0x83, 0x60, 0x80, 64, 0]); // 变速后 480 tick 为 1.0s
        notes.extend_from_slice(&[0x00, 0xFF, 0x2F, 0x00]);

        let bytes = file(&[track(&tempo), track(&notes)], 480);
        let midi = MidiFile::from_bytes(&bytes, "demo.mid").unwrap();
        assert_eq!(midi.format, 1);
        assert_eq!(midi.tracks.len(), 2);
        assert_eq!(midi.tracks[0].name, "Piano");
        assert_eq!(midi.total_notes, 2);
        assert!((midi.bpm - 120.0).abs() < 0.01);
        assert_eq!(midi.time_signature, (4, 4));
        let notes = &midi.notes_by_track[1];
        // tick 0..480 为 120BPM；tick 480 起为 60BPM。
        assert!((notes[0].start_s - 0.0).abs() < 1e-6);
        assert!((notes[0].duration - 0.5).abs() < 1e-6);
        assert!((notes[1].start_s - 0.5).abs() < 1e-6);
        assert!((notes[1].duration - 1.0).abs() < 1e-6);
        assert!((midi.length - 1.5).abs() < 1e-6);
    }

    #[test]
    fn supports_running_status_and_note_on_zero_velocity() {
        // 两条相同状态的 Note On 后接 Note On(vel=0) 关闭第一个音。
        let events = [
            0x00, 0x90, 60, 80, 0x60, 62, 80, 0x60, 60, 0, 0x60, 62, 0, 0x00, 0xFF, 0x2F,
            0x00,
        ];
        let midi = MidiFile::from_bytes(&file(&[track(&events)], 96), "run").unwrap();
        assert_eq!(midi.total_notes, 2);
        assert_eq!(midi.notes_by_track[0][0].pitch, 60);
        assert!((midi.notes_by_track[0][0].duration - 1.0).abs() < 1e-9);
        assert_eq!(midi.notes_by_track[0][1].pitch, 62);
        assert!((midi.notes_by_track[0][1].duration - 1.0).abs() < 1e-9);
    }

    #[test]
    fn supports_smpte_timebase() {
        // -25 fps, 40 ticks/frame => 1000 ticks/s
        let events = [0x00, 0x90, 60, 64, 0x87, 0x68, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00];
        let midi = MidiFile::from_bytes(&file(&[track(&events)], 0xE728), "smpte").unwrap();
        assert!((midi.notes_by_track[0][0].duration - 1.0).abs() < 1e-6);
        assert!((midi.length - 1.0).abs() < 1e-6);
    }

    #[test]
    fn rejects_invalid_files_without_panicking() {
        assert!(MidiFile::from_bytes(b"not midi", "bad").is_err());
        assert!(MidiFile::from_bytes(&file(&[track(&[0x00, 0x90])], 480), "bad").is_err());
        assert!(MidiFile::from_bytes(&file(&[track(&[0x00, 0xFF, 0x2F, 0x00])], 480), "ok").is_ok());
    }
}
