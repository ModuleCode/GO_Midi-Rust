//! 播放引擎：独立线程调度、无锁外发送竞态、毫秒级精确唤醒。
//!
//! 所有键盘发送与释放只发生在播放线程，因此不会出现“UI 刚释放按键、播放线程又按下”
//! 的竞态。AB 循环与自然结束也由引擎在虚拟时间轴上判断，比 UI 轮询更准确。

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use web_time::Instant;

use super::audition::MidiOutput;
use super::keymap::KeyMap;
use super::midi::MidiFile;
use super::ntp::NtpClock;
use super::planner::{plan_events, ChannelConfig, PlanReport, PlaybackOptions, PlannedEvent};
use super::platform::{self, KeyEvent, KeyboardSimulator};

const MAX_TICK: Duration = Duration::from_millis(15);
const SPIN_MARGIN: Duration = Duration::from_micros(900);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EngineStatus {
    #[default]
    Idle,
    Playing,
    Paused,
    Scheduled,
}

impl EngineStatus {
    pub fn label(self) -> &'static str {
        match self {
            EngineStatus::Idle => "待机",
            EngineStatus::Playing => "播放中",
            EngineStatus::Paused => "已暂停",
            EngineStatus::Scheduled => "等待定时",
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, EngineStatus::Idle)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanSummary {
    pub raw_candidates: usize,
    pub note_count: usize,
    pub dropped_unmapped: usize,
    pub dropped_out_of_range: usize,
    pub dropped_unresolved_target: usize,
    pub global_shift: i32,
    pub track_shifts: Vec<i32>,
}

impl PlanSummary {
    pub fn from_report(report: &PlanReport) -> Self {
        Self {
            raw_candidates: report.raw_candidates,
            note_count: report.note_count,
            dropped_unmapped: report.dropped_unmapped,
            dropped_out_of_range: report.dropped_out_of_range,
            dropped_unresolved_target: report.dropped_unresolved_target,
            global_shift: report.global_shift,
            track_shifts: report.track_shifts.clone(),
        }
    }

    pub fn dropped_total(&self) -> usize {
        self.dropped_unmapped + self.dropped_out_of_range + self.dropped_unresolved_target
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EngineSnapshot {
    pub status: EngineStatus,
    pub current_time: f64,
    pub duration: f64,
    pub speed: f64,
    pub active_keys: usize,
    pub plan: PlanSummary,
    /// 每次自然播完 +1；UI 用它触发列表/单曲循环逻辑，不依赖某一帧刚好看到结束。
    pub completion_seq: u64,
    pub loop_a: Option<f64>,
    pub loop_b: Option<f64>,
    pub schedule_target_unix_ms: Option<f64>,
    pub loaded_name: Option<String>,
    pub audition: bool,
    pub audition_error: Option<String>,
}

struct Schedule {
    /// 已经按延迟补偿提前后的 NTP/系统时间（Unix 毫秒）。
    effective_target_unix_ms: f64,
}

#[derive(Clone, Copy, Debug)]
struct AuditionEvent {
    time: f64,
    is_on: bool,
    pitch: u8,
    channel: u8,
    velocity: u8,
    program: u8,
}

struct State {
    running: bool,
    midi: Option<Arc<MidiFile>>,
    keymap: KeyMap,
    channels: Vec<ChannelConfig>,
    options: PlaybackOptions,
    speed: f64,
    status: EngineStatus,
    current_time: f64,
    duration: f64,
    events: Vec<PlannedEvent>,
    summary: PlanSummary,
    plan_dirty: bool,
    release_pending: bool,
    seek_requested: bool,
    next_event_idx: usize,
    loop_a: Option<f64>,
    loop_b: Option<f64>,
    schedule: Option<Schedule>,
    completion_seq: u64,
    /// `(vk, target_hwnd)` → 活跃引用计数，语义与原版一致。
    active_keys: HashMap<(u16, isize), u32>,
    audition: bool,
    /// True only while the worker currently owns an open `AuditionOutput`.
    audition_device_open: bool,
    audition_events: Vec<AuditionEvent>,
    audition_next_idx: usize,
    audition_error: Option<String>,
    #[cfg(target_family = "wasm")]
    web_last_tick: Instant,
}

impl State {
    fn new(keymap: KeyMap, channels: Vec<ChannelConfig>, options: PlaybackOptions, speed: f64) -> Self {
        Self {
            running: true,
            midi: None,
            keymap,
            channels,
            options,
            speed: speed.clamp(0.1, 100.0),
            status: EngineStatus::Idle,
            current_time: 0.0,
            duration: 0.0,
            events: Vec::new(),
            summary: PlanSummary::default(),
            plan_dirty: false,
            release_pending: false,
            seek_requested: false,
            next_event_idx: 0,
            loop_a: None,
            loop_b: None,
            schedule: None,
            completion_seq: 0,
            active_keys: HashMap::new(),
            audition: false,
            audition_device_open: false,
            audition_events: Vec::new(),
            audition_next_idx: 0,
            audition_error: None,
            #[cfg(target_family = "wasm")]
            web_last_tick: Instant::now(),
        }
    }
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
    worker: Mutex<Option<JoinHandle<()>>>,
}

pub struct Engine {
    shared: Arc<Shared>,
}

impl Engine {
    pub fn new(
        keymap: KeyMap,
        channels: Vec<ChannelConfig>,
        options: PlaybackOptions,
        speed: f64,
    ) -> Arc<Self> {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::new(keymap, channels, options, speed)),
            cv: Condvar::new(),
            worker: Mutex::new(None),
        });
        #[cfg(not(target_family = "wasm"))]
        let handle: Option<JoinHandle<()>> = {
            let worker_shared = shared.clone();
            thread::Builder::new()
                .name("go-midi-playback".into())
                .spawn(move || worker_main(worker_shared))
                .ok()
        };
        // The single-threaded browser build has no OS worker thread here.
        // Its engine state is still usable by the shared view, but Windows
        // timed playback/input injection is intentionally unavailable.
        #[cfg(target_family = "wasm")]
        let handle: Option<JoinHandle<()>> = None;
        *shared.worker.lock().unwrap_or_else(|lock| lock.into_inner()) = handle;
        Arc::new(Self { shared })
    }

    pub fn load_midi(&self, midi: Arc<MidiFile>) {
        let mut state = self.lock();
        state.midi = Some(midi);
        state.duration = state.midi.as_ref().map(|m| m.length).unwrap_or(0.0);
        state.current_time = 0.0;
        state.status = EngineStatus::Idle;
        state.loop_a = None;
        state.loop_b = None;
        state.schedule = None;
        state.plan_dirty = true;
        state.release_pending = true;
        state.seek_requested = true;
        state.audition_error = None;
        self.shared.cv.notify_all();
    }

    /// 清空当前文件并停止播放（例如清空列表）。
    pub fn unload(&self) {
        let mut state = self.lock();
        state.status = EngineStatus::Idle;
        state.midi = None;
        state.duration = 0.0;
        state.current_time = 0.0;
        state.events.clear();
        state.summary = PlanSummary::default();
        state.loop_a = None;
        state.loop_b = None;
        state.schedule = None;
        state.release_pending = true;
        state.seek_requested = true;
        state.plan_dirty = false;
        state.audition_events.clear();
        state.audition_next_idx = 0;
        state.audition_error = None;
        self.shared.cv.notify_all();
    }

    pub fn play(&self) -> bool {
        let mut state = self.lock();
        if state.midi.is_none() || state.duration <= 0.0 {
            return false;
        }
        state.schedule = None;
        match state.status {
            EngineStatus::Playing => {}
            EngineStatus::Paused => {
                state.status = EngineStatus::Playing;
            }
            EngineStatus::Idle | EngineStatus::Scheduled => {
                if state.current_time >= state.duration - 1e-6 {
                    state.current_time = 0.0;
                    state.seek_requested = true;
                }
                // 保留 AB 点；从区间外开始播放时直接进入 A 点，符合“进入循环”的直觉。
                if let (Some(a), Some(b)) = (state.loop_a, state.loop_b) {
                    if b > a && !(state.current_time >= a && state.current_time < b) {
                        state.current_time = a;
                        state.seek_requested = true;
                    }
                }
                state.status = EngineStatus::Playing;
            }
        }
        self.shared.cv.notify_all();
        true
    }

    /// 无条件从 00:00 开始播放：即使当前暂停在中间、已经自然结束或已有
    /// AB 循环点，也先把进度归零并重新进入 Playing。AB 点保留，播放经过 B
    /// 点后仍按原区间循环。
    pub fn play_from_start(&self) -> bool {
        let mut state = self.lock();
        if state.midi.is_none() || state.duration <= 0.0 {
            return false;
        }
        state.schedule = None;
        state.current_time = 0.0;
        state.seek_requested = true;
        state.release_pending = true;
        state.status = EngineStatus::Playing;
        self.shared.cv.notify_all();
        true
    }

    pub fn pause(&self) -> bool {
        let mut state = self.lock();
        if state.status != EngineStatus::Playing {
            return false;
        }
        state.status = EngineStatus::Paused;
        state.release_pending = true;
        self.shared.cv.notify_all();
        true
    }

    pub fn toggle_play(&self) -> bool {
        let playing = matches!(self.lock().status, EngineStatus::Playing);
        if playing {
            self.pause();
        } else {
            return self.play();
        }
        true
    }

    pub fn stop(&self) {
        let mut state = self.lock();
        state.status = EngineStatus::Idle;
        state.current_time = 0.0;
        state.schedule = None;
        state.seek_requested = true;
        state.release_pending = true;
        self.shared.cv.notify_all();
    }

    pub fn seek(&self, time_s: f64) {
        let mut state = self.lock();
        if state.midi.is_none() {
            return;
        }
        state.current_time = time_s.clamp(0.0, state.duration);
        state.seek_requested = true;
        state.release_pending = true;
        self.shared.cv.notify_all();
    }

    pub fn set_speed(&self, speed: f64) {
        if !speed.is_finite() {
            return;
        }
        let mut state = self.lock();
        let speed = speed.clamp(0.1, 100.0);
        if (state.speed - speed).abs() > f64::EPSILON {
            state.speed = speed;
            self.shared.cv.notify_all();
        }
    }

    pub fn set_channels(&self, channels: Vec<ChannelConfig>) {
        let mut state = self.lock();
        state.channels = channels;
        state.plan_dirty = true;
        state.release_pending = true;
        self.shared.cv.notify_all();
    }

    pub fn set_options(&self, options: PlaybackOptions) {
        let mut state = self.lock();
        if state.options != options {
            state.options = options;
            state.plan_dirty = true;
            state.release_pending = true;
            self.shared.cv.notify_all();
        }
    }

    pub fn set_keymap(&self, keymap: KeyMap) {
        let mut state = self.lock();
        state.keymap = keymap;
        state.plan_dirty = true;
        state.release_pending = true;
        self.shared.cv.notify_all();
    }

    /// 切换「试听模式」：开启时引擎把原始 MIDI 音符送到 Windows 内置 MIDI
    /// 合成器，不再向任何游戏窗口发送模拟按键。
    pub fn set_audition_mode(&self, enabled: bool) {
        let mut state = self.lock();
        if state.audition == enabled {
            return;
        }
        state.audition = enabled;
        state.audition_error = None;
        state.plan_dirty = true;
        state.release_pending = true;
        state.seek_requested = true;
        self.shared.cv.notify_all();
    }

    /// Wait until the worker has actually closed its Windows MIDI output
    /// handle after `set_audition_mode(false)`. `State::audition` changes
    /// immediately, but MIDI_MAPPER's GS Wavetable Synth permits only one open
    /// handle, so another Engine must not race ahead of the asynchronous drop.
    pub fn wait_until_audition_device_closed(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        let mut state = self.lock();
        while state.audition_device_open {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return false;
            }
            let (guard, _) = self
                .shared
                .cv
                .wait_timeout(state, remaining)
                .unwrap_or_else(|lock| lock.into_inner());
            state = guard;
        }
        true
    }

    /// 设置 AB 循环点。两个都为 `None` 时清除；启用循环由调用方决定是否播放。
    pub fn set_loop_points(&self, a: Option<f64>, b: Option<f64>) {
        let mut state = self.lock();
        match (a, b) {
            (Some(a), Some(b)) if a.is_finite() && b.is_finite() && b > a => {
                let a = a.clamp(0.0, state.duration);
                let b = b.clamp(0.0, state.duration);
                if b > a {
                    state.loop_a = Some(a);
                    state.loop_b = Some(b);
                    self.shared.cv.notify_all();
                }
            }
            _ => {
                state.loop_a = None;
                state.loop_b = None;
                self.shared.cv.notify_all();
            }
        }
    }

    /// 计划在指定的（已含延迟补偿的）Unix 毫秒时间点播放当前曲目。
    pub fn schedule_play(&self, effective_target_unix_ms: f64) -> bool {
        let mut state = self.lock();
        if state.midi.is_none() || state.duration <= 0.0 || !effective_target_unix_ms.is_finite() {
            return false;
        }
        state.current_time = 0.0;
        state.next_event_idx = 0;
        state.audition_next_idx = 0;
        state.seek_requested = true;
        state.release_pending = true;
        state.status = EngineStatus::Scheduled;
        state.schedule = Some(Schedule {
            effective_target_unix_ms,
        });
        self.shared.cv.notify_all();
        true
    }

    pub fn cancel_schedule(&self) {
        let mut state = self.lock();
        if state.status == EngineStatus::Scheduled {
            state.status = EngineStatus::Idle;
            state.schedule = None;
            self.shared.cv.notify_all();
        }
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let state = self.lock();
        EngineSnapshot {
            status: state.status,
            current_time: state.current_time,
            duration: state.duration,
            speed: state.speed,
            active_keys: state.active_keys.len(),
            plan: state.summary.clone(),
            completion_seq: state.completion_seq,
            loop_a: state.loop_a,
            loop_b: state.loop_b,
            schedule_target_unix_ms: state
                .schedule
                .as_ref()
                .map(|schedule| schedule.effective_target_unix_ms),
            loaded_name: state.midi.as_ref().map(|midi| midi.name.clone()),
            audition: state.audition,
            audition_error: state.audition_error.clone(),
        }
    }

    /// Advances the single-threaded Web playback clock once.
    ///
    /// Desktop builds use a dedicated worker thread; browsers have no such
    /// thread in this WASM build, so the UI's 33 ms poll drives the same state
    /// machine here. The shared play/pause/seek/speed/AB/completion semantics
    /// remain intact. Audition events go to the browser WebAudio bridge, while
    /// ordinary mode deliberately sends no OS keyboard input.
    #[cfg(target_family = "wasm")]
    pub fn web_tick(&self) {
        let mut state = self.lock();
        if !state.running {
            return;
        }
        let now = Instant::now();

        if state.release_pending {
            state.release_pending = false;
            state.active_keys.clear();
            state.web_last_tick = now;
            crate::web::web_audio_reset();
        }

        if state.plan_dirty {
            rebuild_plan(&mut state);
            state.plan_dirty = false;
            state.web_last_tick = now;
        }

        if state.seek_requested {
            state.seek_requested = false;
            state.next_event_idx = lower_bound(&state.events, state.current_time);
            state.audition_next_idx =
                lower_bound_audition(&state.audition_events, state.current_time);
            state.web_last_tick = now;
        }

        if state.status == EngineStatus::Scheduled {
            let Some(schedule) = state.schedule.as_ref() else {
                state.status = EngineStatus::Idle;
                state.web_last_tick = now;
                return;
            };
            if NtpClock::global().now_unix_ms() < schedule.effective_target_unix_ms {
                state.web_last_tick = now;
                return;
            }
            state.schedule = None;
            state.status = EngineStatus::Playing;
            state.current_time = 0.0;
            state.next_event_idx = 0;
            state.audition_next_idx = 0;
            state.web_last_tick = now;
        }

        if state.status != EngineStatus::Playing {
            state.web_last_tick = now;
            return;
        }

        let now = Instant::now();
        let dt = now.saturating_duration_since(state.web_last_tick).as_secs_f64();
        state.web_last_tick = now;
        state.current_time += dt * state.speed;

        if let (Some(a), Some(b)) = (state.loop_a, state.loop_b) {
            if b > a && state.current_time >= b {
                state.current_time = a;
                state.next_event_idx = lower_bound(&state.events, a);
                state.audition_next_idx = lower_bound_audition(&state.audition_events, a);
                state.release_pending = true;
                return;
            }
        }

        if state.audition {
            while state.audition_next_idx < state.audition_events.len() {
                let event = state.audition_events[state.audition_next_idx];
                if event.time > state.current_time {
                    break;
                }
                crate::web::web_audio_event(
                    event.is_on,
                    event.pitch,
                    event.channel,
                    event.velocity,
                    event.program,
                );
                state.audition_next_idx += 1;
            }
        } else {
            // Browser builds cannot inject keyboard input into another app,
            // but keep the active-key accounting consistent for the snapshot.
            while state.next_event_idx < state.events.len() {
                let event = state.events[state.next_event_idx];
                if event.time > state.current_time {
                    break;
                }
                if event.is_on {
                    *state
                        .active_keys
                        .entry((event.mapping.vk, event.target_hwnd))
                        .or_insert(0) += 1;
                } else if let Some(count) = state
                    .active_keys
                    .get_mut(&(event.mapping.vk, event.target_hwnd))
                {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        state
                            .active_keys
                            .remove(&(event.mapping.vk, event.target_hwnd));
                    }
                }
                state.next_event_idx += 1;
            }
        }

        if state.duration > 0.0 && state.current_time >= state.duration {
            state.current_time = state.duration;
            state.status = EngineStatus::Idle;
            state.completion_seq = state.completion_seq.wrapping_add(1);
            state.release_pending = true;
            crate::web::web_audio_reset();
        }
    }

    pub fn shutdown(&self) {
        {
            let mut state = self.lock();
            if !state.running {
                // 线程可能还没 join，下面仍接管 handle。
            } else {
                state.running = false;
                state.status = EngineStatus::Idle;
                state.schedule = None;
                state.release_pending = true;
            }
            self.shared.cv.notify_all();
        }
        let handle = self
            .shared
            .worker
            .lock()
            .unwrap_or_else(|lock| lock.into_inner())
            .take();
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.shared
            .state
            .lock()
            .unwrap_or_else(|lock| lock.into_inner())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct AuditionOutput {
    device: MidiOutput,
    last_program: [Option<u8>; 16],
}

impl AuditionOutput {
    fn open() -> Result<Self, String> {
        let device = MidiOutput::open()?;
        Ok(Self {
            device,
            last_program: [None; 16],
        })
    }

    fn reset(&mut self) {
        self.device.reset();
        self.last_program = [None; 16];
    }

    fn send_event(&mut self, event: AuditionEvent) -> bool {
        let channel = event.channel & 0x0F;
        if event.is_on {
            let program = event.program & 0x7F;
            if self.last_program[channel as usize] != Some(program) {
                let message = 0xC0 | channel as u32 | ((program as u32) << 8);
                if !self.device.send(message) {
                    return false;
                }
                self.last_program[channel as usize] = Some(program);
            }
            self.device.send(
                0x90 | channel as u32
                    | ((event.pitch & 0x7F) as u32) << 8
                    | ((event.velocity & 0x7F) as u32) << 16,
            )
        } else {
            self.device.send(
                0x80 | channel as u32 | (((event.pitch & 0x7F) as u32) << 8),
            )
        }
    }
}

fn worker_main(shared: Arc<Shared>) {
    platform::boost_playback_thread();
    let simulator = if cfg!(test) {
        KeyboardSimulator::silent()
    } else {
        KeyboardSimulator::new()
    };
    let mut state = shared
        .state
        .lock()
        .unwrap_or_else(|lock| lock.into_inner());
    let mut last_tick = Instant::now();
    let mut audition_output: Option<AuditionOutput> = None;

    loop {
        if !state.running {
            let keys = take_active_keys(&mut state);
            drop(state);
            simulator.release_keys(&keys);
            simulator.release_safety_modifiers();
            drop(audition_output.take());
            break;
        }

        // 释放、重建与跳转都在发送前串行执行；任何配置热更新都会先抬起旧键。
        if state.release_pending {
            state.release_pending = false;
            let keys = take_active_keys(&mut state);
            drop(state);
            simulator.release_keys(&keys);
            simulator.release_safety_modifiers();
            if let Some(output) = audition_output.as_mut() {
                output.reset();
            }
            state = shared
                .state
                .lock()
                .unwrap_or_else(|lock| lock.into_inner());
            last_tick = Instant::now();
        }

        if state.audition && audition_output.is_none() {
            match AuditionOutput::open() {
                Ok(output) => {
                    audition_output = Some(output);
                    state.audition_device_open = true;
                    state.audition_error = None;
                }
                Err(error) => {
                    state.audition = false;
                    state.audition_device_open = false;
                    state.audition_error = Some(error);
                    state.status = EngineStatus::Idle;
                    state.plan_dirty = true;
                    state.release_pending = true;
                    state.seek_requested = true;
                    shared.cv.notify_all();
                    continue;
                }
            }
        } else if !state.audition && audition_output.is_some() {
            drop(audition_output.take());
            state.audition_device_open = false;
            shared.cv.notify_all();
        }

        if state.plan_dirty {
            rebuild_plan(&mut state);
            state.plan_dirty = false;
            last_tick = Instant::now();
        }

        if state.seek_requested {
            state.seek_requested = false;
            state.next_event_idx = lower_bound(&state.events, state.current_time);
            state.audition_next_idx =
                lower_bound_audition(&state.audition_events, state.current_time);
            last_tick = Instant::now();
        }

        if state.status == EngineStatus::Scheduled {
            let Some(schedule) = state.schedule.as_ref() else {
                state.status = EngineStatus::Idle;
                continue;
            };
            let remaining_ms =
                schedule.effective_target_unix_ms - NtpClock::global().now_unix_ms();
            if remaining_ms <= 0.0 {
                state.schedule = None;
                state.status = EngineStatus::Playing;
                state.current_time = 0.0;
                state.next_event_idx = 0;
                state.audition_next_idx = 0;
                last_tick = Instant::now();
                // 掉入下方 Playing 分支，在目标时刻立即触发起始音符。
            } else {
                let wait_ms = remaining_ms.clamp(1.0, 25.0);
                let (guard, _) = shared
                    .cv
                    .wait_timeout(state, Duration::from_millis(wait_ms as u64))
                    .unwrap_or_else(|lock| lock.into_inner());
                state = guard;
                last_tick = Instant::now();
                continue;
            }
        }

        if state.status != EngineStatus::Playing {
            last_tick = Instant::now();
            state = shared
                .cv
                .wait(state)
                .unwrap_or_else(|lock| lock.into_inner());
            continue;
        }

        let now = Instant::now();
        let dt = now.saturating_duration_since(last_tick).as_secs_f64();
        last_tick = now;
        state.current_time += dt * state.speed;

        // ── AB 循环优先于自然结束判断（B 可以等于曲目结尾）。
        if let (Some(a), Some(b)) = (state.loop_a, state.loop_b) {
            if b > a && state.current_time >= b {
                state.current_time = a;
                state.next_event_idx = lower_bound(&state.events, a);
                state.audition_next_idx = lower_bound_audition(&state.audition_events, a);
                state.release_pending = true;
                last_tick = Instant::now();
                continue;
            }
        }

        let mut batch: Vec<KeyEvent> = Vec::new();
        let mut audition_batch: Vec<AuditionEvent> = Vec::new();
        if state.audition {
            while state.audition_next_idx < state.audition_events.len() {
                let event = state.audition_events[state.audition_next_idx];
                if event.time > state.current_time {
                    break;
                }
                audition_batch.push(event);
                state.audition_next_idx += 1;
            }
        } else {
            while state.next_event_idx < state.events.len() {
                let event = state.events[state.next_event_idx];
                if event.time > state.current_time {
                    break;
                }
                batch.push(KeyEvent {
                    is_on: event.is_on,
                    mapping: event.mapping,
                    target_hwnd: event.target_hwnd,
                });
                if event.is_on {
                    *state
                        .active_keys
                        .entry((event.mapping.vk, event.target_hwnd))
                        .or_insert(0) += 1;
                } else if let Some(count) = state
                    .active_keys
                    .get_mut(&(event.mapping.vk, event.target_hwnd))
                {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        state
                            .active_keys
                            .remove(&(event.mapping.vk, event.target_hwnd));
                    }
                }
                state.next_event_idx += 1;
            }
        }

        let mut completed = false;
        if state.duration > 0.0 && state.current_time >= state.duration {
            state.current_time = state.duration;
            state.status = EngineStatus::Idle;
            state.completion_seq = state.completion_seq.wrapping_add(1);
            state.release_pending = true;
            completed = true;
        }

        let wait = if completed {
            None
        } else {
            Some(next_wait(&state))
        };
        drop(state);

        if !batch.is_empty() {
            simulator.send_key_events(&batch);
        }
        if let Some(output) = audition_output.as_mut() {
            for event in audition_batch {
                if !output.send_event(event) {
                    break;
                }
            }
        }

        // 自然结束：回到循环顶部，release_pending 会安全释放所有仍按住的键。
        let Some(wait) = wait else {
            state = shared
                .state
                .lock()
                .unwrap_or_else(|lock| lock.into_inner());
            continue;
        };

        if wait.is_zero() {
            state = shared
                .state
                .lock()
                .unwrap_or_else(|lock| lock.into_inner());
            continue;
        }
        if wait <= SPIN_MARGIN {
            let deadline = Instant::now() + wait;
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
            state = shared
                .state
                .lock()
                .unwrap_or_else(|lock| lock.into_inner());
            continue;
        }

        state = shared
            .state
            .lock()
            .unwrap_or_else(|lock| lock.into_inner());
        // 发键期间 UI 可能修改了状态：只有仍处于播放且没有待处理工作才等待。
        if state.running
            && state.status == EngineStatus::Playing
            && !state.plan_dirty
            && !state.release_pending
            && !state.seek_requested
        {
            let (guard, _) = shared
                .cv
                .wait_timeout(state, wait.saturating_sub(SPIN_MARGIN))
                .unwrap_or_else(|lock| lock.into_inner());
            state = guard;
        }
    }

    platform::restore_playback_thread();
}

fn take_active_keys(state: &mut State) -> Vec<(u16, isize)> {
    let keys: Vec<(u16, isize)> = state.active_keys.drain().map(|(key, _)| key).collect();
    keys
}

fn lower_bound(events: &[PlannedEvent], time: f64) -> usize {
    events.partition_point(|event| event.time < time)
}

fn lower_bound_audition(events: &[AuditionEvent], time: f64) -> usize {
    events.partition_point(|event| event.time < time)
}

fn build_audition_events(midi: &MidiFile) -> Vec<AuditionEvent> {
    let mut events = Vec::with_capacity(midi.total_notes.saturating_mul(2));
    for note in midi.notes_sorted() {
        if note.duration <= 0.0 || note.velocity == 0 {
            continue;
        }
        events.push(AuditionEvent {
            time: note.start_s,
            is_on: true,
            pitch: note.pitch,
            channel: note.channel,
            velocity: note.velocity,
            program: note.program,
        });
        events.push(AuditionEvent {
            time: note.end_s(),
            is_on: false,
            pitch: note.pitch,
            channel: note.channel,
            velocity: 0,
            program: note.program,
        });
    }
    events.sort_by(|left, right| {
        left.time
            .total_cmp(&right.time)
            .then_with(|| left.is_on.cmp(&right.is_on))
            .then_with(|| left.channel.cmp(&right.channel))
            .then_with(|| left.pitch.cmp(&right.pitch))
    });
    events
}

fn rebuild_plan(state: &mut State) {
    if let Some(midi) = state.midi.clone() {
        let report = plan_events(midi.as_ref(), &state.keymap, &state.channels, &state.options);
        state.summary = PlanSummary::from_report(&report);
        state.events = report.events;
        if state.audition {
            state.audition_events = build_audition_events(midi.as_ref());
        } else {
            state.audition_events.clear();
        }
    } else {
        state.summary = PlanSummary::default();
        state.events.clear();
        state.audition_events.clear();
    }
    state.next_event_idx = lower_bound(&state.events, state.current_time);
    state.audition_next_idx =
        lower_bound_audition(&state.audition_events, state.current_time);
}

fn next_wait(state: &State) -> Duration {
    let speed = state.speed.max(0.1);
    let mut remaining_s = MAX_TICK.as_secs_f64() * speed;
    let next_event_time = if state.audition {
        state
            .audition_events
            .get(state.audition_next_idx)
            .map(|event| event.time)
    } else {
        state.events.get(state.next_event_idx).map(|event| event.time)
    };
    if let Some(next) = next_event_time {
        remaining_s = remaining_s.min((next - state.current_time).max(0.0));
    }
    if let (Some(a), Some(b)) = (state.loop_a, state.loop_b) {
        if b > a {
            remaining_s = remaining_s.min((b - state.current_time).max(0.0));
        }
    }
    if state.duration > state.current_time {
        remaining_s = remaining_s.min(state.duration - state.current_time);
    } else {
        remaining_s = 0.0;
    }
    Duration::from_secs_f64((remaining_s / speed).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::midi::MidiFile;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn tiny_midi() -> Arc<MidiFile> {
        // 极简 Format 0：C4 音符，480 ticks，120 BPM => 0.5 秒。
        let bytes: Vec<u8> = vec![
            0x4D, 0x54, 0x68, 0x64, 0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0, 0x4D, 0x54, 0x72,
            0x6B, 0, 0, 0, 20, 0x00, 0xFF, 0x51, 0x03, 0x07, 0xA1, 0x20, 0x00, 0x90, 60, 100,
            0x83, 0x60, 0x80, 60, 0, 0x00, 0xFF, 0x2F, 0x00,
        ];
        Arc::new(MidiFile::from_bytes(&bytes, "tiny.mid").unwrap())
    }

    #[test]
    fn load_plan_play_complete_sequence() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        assert!(engine.play());
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            let snapshot = engine.snapshot();
            if snapshot.completion_seq >= 1 {
                assert_eq!(snapshot.status, EngineStatus::Idle);
                assert!((snapshot.current_time - 0.5).abs() < 0.05);
                assert_eq!(snapshot.plan.note_count, 1);
                break;
            }
            assert!(Instant::now() < deadline, "playback did not complete in time");
            thread::sleep(Duration::from_millis(10));
        }
        engine.shutdown();
    }

    #[test]
    fn pause_stop_and_seek_are_consistent() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        engine.play();
        thread::sleep(Duration::from_millis(80));
        assert!(engine.pause());
        thread::sleep(Duration::from_millis(40));
        let paused = engine.snapshot();
        assert_eq!(paused.status, EngineStatus::Paused);
        let time = paused.current_time;
        thread::sleep(Duration::from_millis(80));
        assert!((engine.snapshot().current_time - time).abs() < 1e-6);
        engine.seek(0.25);
        let after_seek = engine.snapshot();
        assert_eq!(after_seek.status, EngineStatus::Paused);
        assert!((after_seek.current_time - 0.25).abs() < 1e-6);
        assert!(engine.play());
        thread::sleep(Duration::from_millis(40));
        engine.stop();
        let stopped = engine.snapshot();
        assert_eq!(stopped.status, EngineStatus::Idle);
        assert_eq!(stopped.current_time, 0.0);
        assert_eq!(stopped.active_keys, 0);
        engine.shutdown();
    }

    #[test]
    fn ab_loop_repeats_without_completing() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        engine.set_loop_points(Some(0.05), Some(0.30));
        engine.play();
        thread::sleep(Duration::from_millis(700));
        let snap = engine.snapshot();
        assert_eq!(snap.completion_seq, 0, "AB loop should prevent natural completion");
        assert_eq!(snap.status, EngineStatus::Playing);
        assert!(snap.current_time >= 0.05 && snap.current_time < 0.30 + 0.05);
        engine.set_loop_points(None, None);
        let deadline = Instant::now() + Duration::from_secs(2);
        while engine.snapshot().completion_seq == 0 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(engine.snapshot().completion_seq, 1);
        engine.shutdown();
    }

    #[test]
    fn config_change_while_playing_releases_keys_and_replans() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        engine.play();
        thread::sleep(Duration::from_millis(30));
        let mut channels = ChannelConfig::default_channels();
        channels[0].enabled = false;
        engine.set_channels(channels);
        thread::sleep(Duration::from_millis(40));
        let snap = engine.snapshot();
        assert_eq!(snap.plan.note_count, 0);
        assert_eq!(snap.active_keys, 0);
        engine.shutdown();
    }

    #[test]
    fn schedule_triggers_at_target() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        let target = NtpClock::global().now_unix_ms() + 150.0;
        assert!(engine.schedule_play(target));
        assert_eq!(engine.snapshot().status, EngineStatus::Scheduled);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(engine.snapshot().status, EngineStatus::Scheduled);
        let deadline = Instant::now() + Duration::from_secs(2);
        while engine.snapshot().status == EngineStatus::Scheduled && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(engine.snapshot().status, EngineStatus::Playing);
        assert!(engine.snapshot().current_time < 0.15);
        engine.cancel_schedule();
        engine.stop();
        engine.shutdown();
    }

    #[test]
    fn hotkey_toggle_style_calls_are_thread_safe() {
        let engine = Engine::new(
            KeyMap::ff14(),
            ChannelConfig::default_channels(),
            PlaybackOptions { min_pitch: 0, max_pitch: 127, decompose: false },
            1.0,
        );
        engine.load_midi(tiny_midi());
        let toggled = Arc::new(AtomicBool::new(false));
        let engine2 = engine.clone();
        let toggled2 = toggled.clone();
        thread::spawn(move || {
            toggled2.store(engine2.toggle_play(), Ordering::SeqCst);
        })
        .join()
        .unwrap();
        assert!(toggled.load(Ordering::SeqCst));
        thread::sleep(Duration::from_millis(20));
        assert_eq!(engine.snapshot().status, EngineStatus::Playing);
        engine.shutdown();
    }

}
