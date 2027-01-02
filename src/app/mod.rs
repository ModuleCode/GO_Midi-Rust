//! 应用状态与交互逻辑。界面绘制位于 `render` 子模块。

mod render;
mod online;
mod ai_editor;
#[cfg(not(target_family = "wasm"))]
mod ai_native;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use web_time::Instant;

use chrono::{Local, LocalResult, NaiveDate, NaiveTime, TimeZone};
use gpui_kit::component::combobox::{ComboboxEvent, ComboboxState};
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::searchable_list::{SearchableListItem, SearchableVec};
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue, ValueMapping};
use gpui_kit::component::{IconName, StyledExt as _, WindowExt as _};
use gpui_kit::*;

use crate::core::config::{AiDevice, AiModelSize, AppConfig, ConfigStore, PlayMode, Playlist};
use crate::core::engine::{Engine, EngineSnapshot, EngineStatus};
use crate::core::hotkey::GlobalHotkey;
use crate::core::keymap::{
    KEYMAP_FF14_ID, KEYMAP_YYS_ID, KeyMap, builtin_keymap, builtin_name, parse_key_string,
};
use crate::core::midi::MidiFile;
use crate::core::ntp::{NtpClock, NtpSnapshot};
use crate::core::platform::{self, WindowInfo};
use crate::core::planner::{ChannelConfig, WindowTarget};
use crate::core::util::{decode_text_bytes, format_time};
use online::{DownloadOutcome, OnlineMidi, SearchOutcome};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Warning,
    Error,
}

pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub expires_at: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AppTab {
    Local,
    Online,
    Ai,
    Settings,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum AiTranscriptionState {
    Idle,
    Selected {
        source_name: String,
    },
    Working {
        source_name: String,
        stage: String,
        progress: f32,
    },
    Adjusting {
        source_name: String,
        midi_name: String,
        midi_path: String,
        note_count: usize,
        duration: f64,
        added_to: Option<String>,
    },
    Ready {
        source_name: String,
        midi_name: String,
        midi_path: String,
        note_count: usize,
        duration: f64,
        added_to: Option<String>,
    },
    Failed {
        source_name: Option<String>,
        message: String,
    },
}

pub(crate) enum NativeAiEvent {
    Progress { stage: String, progress: f32 },
    Done { midi_name: String, bytes: Vec<u8> },
    Failed { message: String },
}

/// 播放列表 Combobox 的选项：带文件夹图标、名称与曲目数量。
#[derive(Clone)]
pub(crate) struct PlaylistComboItem {
    pub(crate) value: usize,
    pub(crate) title: SharedString,
    pub(crate) count: usize,
}

impl SearchableListItem for PlaylistComboItem {
    type Value = usize;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(crate::theme::icon(
                IconName::Folder,
                15.,
                crate::theme::col(crate::theme::MUTED),
            ))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(11.))
                    .text_color(crate::theme::col(crate::theme::FAINT))
                    .child(format!("{} 首", self.count)),
            )
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }
}

/// 音轨 Combobox 的选项：`None` 表示全部音轨；空音轨保留但显示为灰色且不可选。
#[derive(Clone)]
pub(crate) struct TrackComboItem {
    pub(crate) value: Option<usize>,
    pub(crate) title: SharedString,
    pub(crate) empty: bool,
}

impl TrackComboItem {
    fn all_tracks() -> Self {
        Self {
            value: None,
            title: "全部音轨".into(),
            empty: false,
        }
    }
}

impl SearchableListItem for TrackComboItem {
    type Value = Option<usize>;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .text_color(crate::theme::col(if self.empty {
                crate::theme::FAINT
            } else {
                crate::theme::TEXT_SOFT
            }))
            .child(div().min_w_0().truncate().child(self.title.clone()))
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn disabled(&self) -> bool {
        self.empty
    }
}

/// 通道窗口下拉的选项：前台窗口 / 实际窗口 / 等待恢复的窗口。
#[derive(Clone)]
pub(crate) struct WindowComboItem {
    pub(crate) value: String,
    pub(crate) title: SharedString,
    pub(crate) subtitle: SharedString,
    pub(crate) icon: IconName,
}

impl WindowComboItem {
    fn foreground() -> Self {
        Self {
            value: "none".to_string(),
            title: "未选择".into(),
            subtitle: "前台窗口（SendInput）".into(),
            icon: IconName::Globe,
        }
    }

    fn from_window(window: &WindowInfo) -> Self {
        let title = if window.title.trim().is_empty() {
            window.process.clone()
        } else {
            window.title.clone()
        };
        Self {
            value: window_combo_key(window),
            title: title.into(),
            subtitle: format!("{} · PID {}", window.process, window.pid).into(),
            icon: IconName::Frame,
        }
    }

    fn pending(target: &WindowTarget) -> Self {
        let title = if target.title.trim().is_empty() {
            target.process.clone()
        } else {
            target.title.clone()
        };
        Self {
            value: window_pending_key(target),
            title: format!("{title}（等待恢复）").into(),
            subtitle: format!("{} · PID {}", target.process, target.pid).into(),
            icon: IconName::Frame,
        }
    }
}

impl SearchableListItem for WindowComboItem {
    type Value = String;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn render(&self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .child(crate::theme::icon(
                self.icon.clone(),
                15.,
                crate::theme::col(crate::theme::MUTED),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .truncate()
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .truncate()
                            .text_color(crate::theme::col(crate::theme::FAINT))
                            .child(self.subtitle.clone()),
                    ),
            )
    }

    fn value(&self) -> &Self::Value {
        &self.value
    }

    fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        self.title.to_lowercase().contains(&query)
            || self.subtitle.to_lowercase().contains(&query)
    }
}

fn window_combo_key(window: &WindowInfo) -> String {
    format!("window:{}:{}", window.hwnd, window.pid)
}

fn window_pending_key(target: &WindowTarget) -> String {
    format!("pending:{}:{}:{}", target.pid, target.hwnd, target.title)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogKind {
    NewPlaylist,
    RenamePlaylist(usize),
    RenameAiMidi,
    RenameTrack(usize),
    ClearPlaylist,
    DeletePlaylist(usize),
}

pub struct DialogState {
    pub kind: DialogKind,
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub danger: bool,
}

fn normalize_ai_midi_stem(input: &str) -> Result<String, String> {
    let trimmed = input.trim();
    let lower = trimmed.to_ascii_lowercase();
    let stem = if lower.ends_with(".mid") {
        &trimmed[..trimmed.len() - 4]
    } else if lower.ends_with(".midi") {
        &trimmed[..trimmed.len() - 5]
    } else {
        trimmed
    }
    .trim();
    if stem.is_empty() {
        return Err("MIDI 文件名不能为空".to_string());
    }
    if stem == "." || stem == ".." || stem.ends_with('.') {
        return Err("MIDI 文件名不能以句点结尾".to_string());
    }
    if stem
        .chars()
        .any(|character| character.is_control() || matches!(character, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err("MIDI 文件名不能包含 \\ / : * ? \" < > | 等字符".to_string());
    }
    Ok(stem.to_string())
}

/// Older releases did not persist AI origin. Recognize named legacy outputs and
/// the byte-exact canonical export shape so already-renamed AI tracks also get
/// the green label without guessing from a matching song title alone.
fn backfill_ai_generated_files(config: &mut AppConfig) -> bool {
    let mut candidates: Vec<String> = config
        .playlists
        .iter()
        .flat_map(|playlist| playlist.files.iter().cloned())
        .chain(config.last_file.iter().cloned())
        .collect();
    let mut seen = HashSet::new();
    candidates.retain(|path| seen.insert(path.clone()));
    let mut changed = false;
    for path in candidates {
        if config.ai_generated_files.iter().any(|known| known == &path) {
            continue;
        }
        if looks_like_legacy_ai_path(&path) {
            config.ai_generated_files.push(path);
            changed = true;
        }
    }
    changed
}

fn looks_like_legacy_ai_path(path: &str) -> bool {
    let path_ref = Path::new(path);
    let Some(file_name) = path_ref.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    file_name.to_ascii_lowercase().contains(" (ai)")
        || std::fs::read(path_ref)
            .ok()
            .is_some_and(|bytes| ai_editor::looks_like_ai_export(&bytes, file_name))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerKind {
    Window(usize),
    Track(usize),
    Playlist,
    Keymap,
}

pub struct PickerState {
    pub kind: PickerKind,
    pub query: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbPoint {
    A,
    B,
}

#[derive(Clone)]
pub struct TrackDrag {
    pub from: usize,
    pub title: String,
    pub subtitle: String,
}

impl Render for TrackDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_4()
            .py_3()
            .rounded(px(crate::theme::CONTROL_RADIUS))
            .bg(crate::theme::col(crate::theme::ACCENT))
            .text_color(crate::theme::col(0xFFFFFF))
            .shadow_lg()
            .child(self.title.clone())
            .child(
                div()
                    .text_size(px(11.))
                    .opacity(0.75)
                    .child(self.subtitle.clone()),
            )
    }
}

pub struct AppView {
    pub(crate) config_store: ConfigStore,
    pub(crate) config: AppConfig,
    pub(crate) engine: Arc<Engine>,
    pub(crate) keymap: KeyMap,
    pub(crate) midi: Option<Arc<MidiFile>>,
    pub(crate) loaded_path: Option<String>,
    pub(crate) selected_track: Option<usize>,
    pub(crate) track_scroll: ScrollHandle,
    pub(crate) midi_cache: HashMap<String, Arc<MidiFile>>,
    pub(crate) snapshot: EngineSnapshot,
    pub(crate) last_completion_seq: u64,
    pub(crate) last_audition_error: Option<String>,
    pub(crate) ntp: NtpSnapshot,
    pub(crate) last_second: i64,
    pub(crate) windows: Vec<WindowInfo>,
    pub(crate) last_window_scan: Instant,
    pub(crate) elevated: bool,
    pub(crate) hotkey: GlobalHotkey,
    pub(crate) hotkey_registered: bool,
    pub(crate) hotkey_error: Option<String>,
    pub(crate) search_query: String,
    pub(crate) search_input: Entity<InputState>,
    pub(crate) dialog_input: Entity<InputState>,
    pub(crate) picker_input: Entity<InputState>,
    pub(crate) binding_input: Entity<InputState>,
    pub(crate) schedule_input: Entity<InputState>,
    pub(crate) latency_input: Entity<InputState>,
    pub(crate) active_tab: AppTab,
    pub(crate) online_search_input: Entity<InputState>,
    pub(crate) online_query: String,
    pub(crate) online_page: usize,
    pub(crate) online_results: Vec<OnlineMidi>,
    pub(crate) online_searching: bool,
    pub(crate) online_error: Option<String>,
    pub(crate) online_request_seq: u64,
    pub(crate) online_search_rx: Option<Receiver<SearchOutcome>>,
    pub(crate) online_downloading_id: Option<String>,
    pub(crate) online_download_rx: Option<Receiver<DownloadOutcome>>,
    pub(crate) ai_transcription: AiTranscriptionState,
    pub(crate) ai_edit: Option<ai_editor::AiEditorState>,
    pub(crate) ai_preview_engine: Option<Arc<Engine>>,
    pub(crate) ai_preview_restore_audition: bool,
    pub(crate) ai_roll_bounds: Option<Bounds<Pixels>>,
    pub(crate) ai_roll_pan: Option<(f32, f64)>,
    pub(crate) ai_native_rx: Option<Receiver<NativeAiEvent>>,
    pub(crate) ai_native_source_path: Option<PathBuf>,
    pub(crate) speed_input: Entity<InputState>,
    pub(crate) speed_slider: Entity<SliderState>,
    pub(crate) progress_slider: Entity<SliderState>,
    pub(crate) ab_slider: Entity<SliderState>,
    pub(crate) progress_dragging: bool,
    pub(crate) track_combos: Vec<Entity<ComboboxState<SearchableVec<TrackComboItem>>>>,
    pub(crate) transpose_inputs: Vec<Entity<InputState>>,
    pub(crate) combo_track_labels: Vec<String>,
    pub(crate) playlist_combo: Entity<ComboboxState<SearchableVec<PlaylistComboItem>>>,
    pub(crate) combo_playlist_snapshot: Vec<(String, usize)>,
    pub(crate) window_combos: Vec<Entity<ComboboxState<SearchableVec<WindowComboItem>>>>,
    pub(crate) combo_window_snapshot: Vec<Vec<(String, String, String)>>,
    pub(crate) dialog: Option<DialogState>,
    pub(crate) picker: Option<PickerState>,
    pub(crate) edit_pitch: u8,
    pub(crate) toast: Option<Toast>,
    pub(crate) custom_keymaps: Vec<(String, String)>,
    pub(crate) ab_a: Option<f64>,
    pub(crate) ab_b: Option<f64>,
    pub(crate) ab_drag: Option<AbPoint>,
    pub(crate) scrubbing: bool,
    pub(crate) scrub_resume: bool,
    pub(crate) channels_config_open: bool,
    pub(crate) channels_expanded: bool,
    pub(crate) roll_bounds: Option<Bounds<Pixels>>,
    pub(crate) schedule_original_target_ms: Option<f64>,
    pub(crate) _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        config_store: ConfigStore,
        mut config: AppConfig,
        startup_notice: Option<String>,
    ) -> Self {
        if backfill_ai_generated_files(&mut config) {
            let _ = config_store.save(&config);
        }
        #[cfg(not(target_family = "wasm"))]
        ai_native::set_keep_backend_resident(config.ai_keep_backend_in_memory);
        let (keymap, effective_source, effective_name, keymap_notice) =
            load_configured_keymap(&config_store, &config);
        if effective_source != config.keymap_source || effective_name != config.keymap_name {
            config.keymap_source = effective_source;
            config.keymap_name = effective_name;
        }

        let mut windows = platform::enumerate_windows();
        let channels_changed = resolve_channel_windows(&mut config.channels, &windows);

        let engine = Engine::new(
            keymap.clone(),
            config.channels.clone(),
            config.options(),
            config.speed,
        );
        let ntp = NtpClock::global();
        ntp.start_auto_sync();

        let hotkey = GlobalHotkey::start({
            let engine = engine.clone();
            move || {
                engine.toggle_play();
            }
        });
        let hotkey_registered = hotkey.is_registered();
        let hotkey_error = hotkey.error();

        let search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("按曲名搜索当前列表…")
        });
        let online_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("搜索 MidiShow 的 MIDI、作者…")
        });
        let dialog_input = cx.new(|cx| InputState::new(window, cx).placeholder("输入名称…"));
        let picker_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("搜索窗口标题、进程或音轨名…"));
        let binding_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("例如 q、q+、c-、LMB*")
        });
        let schedule_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("HH:MM:SS")
                .default_value(default_schedule_time())
        });
        let speed_input = cx.new(|cx| {
            InputState::new(window, cx)
                .min(0.1)
                .max(100.0)
                .step(0.1)
                .default_value(format!("{:.1}", config.speed))
        });
        let latency_input = cx.new(|cx| {
            InputState::new(window, cx)
                .min(0.0)
                .max(60_000.0)
                .step(10.0)
                .default_value(config.latency_comp_ms.to_string())
        });
        let initial_channel_count = config.channels.len();
        let mut transpose_inputs: Vec<Entity<InputState>> = Vec::new();
        for index in 0..initial_channel_count {
            let value = config.channels.get(index).map(|channel| channel.transpose).unwrap_or(0);
            transpose_inputs.push(cx.new(|cx| {
                InputState::new(window, cx)
                    .min(-24.0)
                    .max(24.0)
                    .step(1.0)
                    .default_value(value.to_string())
            }));
        }
        let speed_slider = cx.new(|_| {
            SliderState::new()
                .min(0.1)
                .max(100.0)
                .step(0.1)
                .mapping(ValueMapping::Logarithmic)
                .default_value(config.speed as f32)
        });
        let progress_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(1.0)
                .step(0.001)
                .default_value(0.0_f32)
        });
        let ab_slider = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(1.0)
                .step(0.001)
                .default_value((0.0_f32, 1.0_f32))
        });
        let mut track_combos: Vec<Entity<ComboboxState<SearchableVec<TrackComboItem>>>> = Vec::new();
        for _ in 0..initial_channel_count {
            track_combos.push(cx.new(|cx| {
                ComboboxState::new(
                    SearchableVec::new(vec![TrackComboItem::all_tracks()]),
                    Vec::new(),
                    window,
                    cx,
                )
            }));
        }
        let combo_track_labels = vec!["全部音轨".to_string()];
        let playlist_combo_items: Vec<PlaylistComboItem> = config
            .playlists
            .iter()
            .enumerate()
            .map(|(index, playlist)| PlaylistComboItem {
                value: index,
                title: playlist.name.clone().into(),
                count: playlist.files.len(),
            })
            .collect();
        let combo_playlist_snapshot = playlist_combo_items
            .iter()
            .map(|item| (item.title.to_string(), item.count))
            .collect();
        let playlist_combo = cx.new(|cx| {
            ComboboxState::new(
                SearchableVec::new(playlist_combo_items),
                Vec::new(),
                window,
                cx,
            )
            .searchable(true)
        });
        let mut window_combos: Vec<Entity<ComboboxState<SearchableVec<WindowComboItem>>>> =
            Vec::new();
        for _ in 0..initial_channel_count {
            window_combos.push(cx.new(|cx| {
                ComboboxState::new(
                    SearchableVec::new(vec![WindowComboItem::foreground()]),
                    Vec::new(),
                    window,
                    cx,
                )
                .searchable(true)
            }));
        }
        let combo_window_snapshot = vec![Vec::new(); initial_channel_count];

        let mut subscriptions = Vec::new();
        subscriptions.push(cx.subscribe_in(
            &search_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = input.read(cx).value().to_string();
                    if this.search_query != query {
                        this.search_query = query;
                        cx.notify();
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &online_search_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.start_online_search(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &dialog_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.confirm_dialog(window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &picker_input,
            window,
            |this, input, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    if let Some(picker) = &mut this.picker {
                        picker.query = input.read(cx).value().to_string();
                        cx.notify();
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &binding_input,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.apply_binding(window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &schedule_input,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.schedule_from_input(cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &speed_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let raw = input.read(cx).value().to_string();
                    if let Ok(parsed) = raw.trim().parse::<f64>() {
                        let speed = ((parsed * 10.0).round() / 10.0).clamp(0.1, 100.0);
                        if (speed - this.config.speed).abs() > 1e-9 {
                            this.config.speed = speed;
                            this.engine.set_speed(speed);
                            this.save_config_quiet(cx);
                            cx.notify();
                        }
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let text = format!("{:.1}", this.config.speed);
                    input.update(cx, |state, cx| state.set_value(text, window, cx));
                }
                _ => {}
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &latency_input,
            window,
            |this, input, event: &InputEvent, window, cx| match event {
                InputEvent::Change => {
                    let raw = input.read(cx).value().to_string();
                    if let Ok(parsed) = raw.trim().parse::<i64>() {
                        let next = parsed.clamp(0, 60_000) as u64;
                        if next != this.config.latency_comp_ms {
                            this.config.latency_comp_ms = next;
                            this.save_config_quiet(cx);
                            cx.notify();
                        }
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let text = this.config.latency_comp_ms.to_string();
                    input.update(cx, |state, cx| state.set_value(text, window, cx));
                }
                _ => {}
            },
        ));
        for (index, input) in transpose_inputs.iter().enumerate() {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                move |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let raw = input.read(cx).value().to_string();
                        if let Ok(parsed) = raw.trim().parse::<i32>() {
                            let next = parsed.clamp(-24, 24);
                            let changed = this
                                .config
                                .channels
                                .get(index)
                                .is_some_and(|channel| channel.transpose != next);
                            if changed {
                                this.config.channels[index].transpose = next;
                                this.apply_channels(cx);
                            }
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        let value = this
                            .config
                            .channels
                            .get(index)
                            .map(|channel| channel.transpose)
                            .unwrap_or(0);
                        input.update(cx, |state, cx| {
                            state.set_value(value.to_string(), window, cx);
                        });
                    }
                    _ => {}
                },
            ));
        }
        subscriptions.push(cx.subscribe_in(
            &speed_slider,
            window,
            |this, state, event: &SliderEvent, _, cx| {
                match event {
                    SliderEvent::Change(_) => {
                        let speed = state.read(cx).value().end().clamp(0.1, 100.0) as f64;
                        this.config.speed = speed;
                        this.engine.set_speed(speed);
                        cx.notify();
                    }
                    SliderEvent::Release(_) => {
                        let speed = state.read(cx).value().end().clamp(0.1, 100.0) as f64;
                        this.config.speed = speed;
                        this.engine.set_speed(speed);
                        this.save_config(cx);
                        cx.notify();
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &progress_slider,
            window,
            |this, state, event: &SliderEvent, window, cx| {
                let duration = this.midi.as_ref().map(|midi| midi.length).unwrap_or(0.0);
                if duration <= 0.0 {
                    return;
                }
                match event {
                    SliderEvent::Change(value) => {
                        if !this.progress_dragging {
                            this.progress_dragging = true;
                            this.scrub_resume = this.engine.snapshot().status == EngineStatus::Idle;
                        }
                        let time = value.end().clamp(0.0, 1.0) as f64 * duration;
                        this.engine.seek(time);
                        this.snapshot = this.engine.snapshot();
                        cx.notify();
                    }
                    SliderEvent::Release(_) => {
                        let time = state.read(cx).value().end().clamp(0.0, 1.0) as f64 * duration;
                        this.engine.seek(time);
                        this.progress_dragging = false;
                        if this.scrub_resume {
                            this.scrub_resume = false;
                            this.engine.play();
                        }
                        this.snapshot = this.engine.snapshot();
                        cx.notify();
                        let _ = window;
                    }
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &ab_slider,
            window,
            |this, _, event: &SliderEvent, _, cx| {
                let SliderEvent::Change(value) = event else {
                    return;
                };
                let SliderValue::Range(start, end) = *value else {
                    return;
                };
                let Some(midi) = this.midi.as_ref() else {
                    return;
                };
                let duration = midi.length;
                if duration <= 0.0 {
                    return;
                }
                let a = start.clamp(0.0, 1.0) as f64 * duration;
                let b = end.clamp(0.0, 1.0) as f64 * duration;
                if b - a < 0.02 {
                    return;
                }
                this.ab_a = Some(a);
                this.ab_b = Some(b);
                this.engine.set_loop_points(Some(a), Some(b));
                cx.notify();
            },
        ));
        for (index, combo) in track_combos.iter().enumerate() {
            subscriptions.push(cx.subscribe(
                combo,
                move |this, _, event: &ComboboxEvent<SearchableVec<TrackComboItem>>, cx| {
                    let ComboboxEvent::Change(values) = event else {
                        return;
                    };
                    let Some(value) = values.first() else {
                        return;
                    };
                    let track = *value;
                    if this
                        .config
                        .channels
                        .get(index)
                        .is_some_and(|channel| channel.track != track)
                    {
                        this.choose_track(index, track, cx);
                    }
                },
            ));
        }
        subscriptions.push(cx.subscribe_in(
            &playlist_combo,
            window,
            move |this,
                  _,
                  event: &ComboboxEvent<SearchableVec<PlaylistComboItem>>,
                  window,
                  cx| {
                let ComboboxEvent::Change(values) = event else {
                    return;
                };
                let Some(index) = values.first().copied() else {
                    return;
                };
                if index < this.config.playlists.len() && this.config.current_playlist != index {
                    this.switch_playlist(index, window, cx);
                    this.sync_playlist_combo(window, cx);
                }
            },
        ));
        for (index, combo) in window_combos.iter().enumerate() {
            subscriptions.push(cx.subscribe(
                combo,
                move |this, _, event: &ComboboxEvent<SearchableVec<WindowComboItem>>, cx| {
                    let ComboboxEvent::Change(values) = event else {
                        return;
                    };
                    let Some(value) = values.first() else {
                        return;
                    };
                    if value == "none" {
                        if this
                            .config
                            .channels
                            .get(index)
                            .is_some_and(|channel| channel.window.is_some())
                        {
                            this.choose_window(index, None, cx);
                        }
                    } else if let Some(window) = this
                        .windows
                        .iter()
                        .find(|window| window_combo_key(window) == *value)
                        .cloned()
                    {
                        let unchanged = this
                            .config
                            .channels
                            .get(index)
                            .and_then(|channel| channel.window.as_ref())
                            .is_some_and(|target| {
                                target.hwnd == window.hwnd && target.pid == window.pid
                            });
                        if !unchanged {
                            this.choose_window(index, Some(&window), cx);
                        }
                    }
                },
            ));
        }

        let custom_keymaps = discover_custom_keymaps(&config_store);
        let now = Instant::now();
        let first_notice = startup_notice.or(keymap_notice);

        let mut view = Self {
            config_store,
            config,
            engine,
            keymap,
            midi: None,
            loaded_path: None,
            selected_track: None,
            track_scroll: ScrollHandle::new(),
            midi_cache: HashMap::new(),
            snapshot: EngineSnapshot::default(),
            last_completion_seq: 0,
            last_audition_error: None,
            ntp: ntp.snapshot(),
            last_second: (ntp.now_unix_ms() / 1000.0) as i64,
            windows: std::mem::take(&mut windows),
            last_window_scan: now,
            elevated: platform::is_elevated(),
            hotkey,
            hotkey_registered,
            hotkey_error,
            search_query: String::new(),
            search_input,
            dialog_input,
            picker_input,
            binding_input,
            schedule_input,
            latency_input,
            active_tab: AppTab::Local,
            online_search_input,
            online_query: String::new(),
            online_page: 1,
            online_results: Vec::new(),
            online_searching: false,
            online_error: None,
            online_request_seq: 0,
            online_search_rx: None,
            online_downloading_id: None,
            online_download_rx: None,
            ai_transcription: AiTranscriptionState::Idle,
            ai_edit: None,
            ai_preview_engine: None,
            ai_preview_restore_audition: false,
            ai_roll_bounds: None,
            ai_roll_pan: None,
            ai_native_rx: None,
            ai_native_source_path: None,
            speed_input,
            speed_slider,
            progress_slider,
            ab_slider,
            progress_dragging: false,
            track_combos,
            transpose_inputs,
            combo_track_labels,
            playlist_combo,
            combo_playlist_snapshot,
            window_combos,
            combo_window_snapshot,
            dialog: None,
            picker: None,
            edit_pitch: 60,
            toast: None,
            custom_keymaps,
            ab_a: None,
            ab_b: None,
            ab_drag: None,
            scrubbing: false,
            scrub_resume: false,
            channels_config_open: false,
            channels_expanded: false,
            roll_bounds: None,
            schedule_original_target_ms: None,
            _subscriptions: subscriptions,
        };
        view.snapshot = view.engine.snapshot();
        view.last_completion_seq = view.snapshot.completion_seq;
        view.config.speed = view.config.speed.clamp(0.1, 100.0);

        let restored = view
            .config
            .last_file
            .clone()
            .filter(|path| {
                view.config
                    .current_playlist()
                    .is_some_and(|playlist| playlist.files.iter().any(|file| file == path))
            })
            .filter(|path| view.track_available(path));
        let cli_file = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .find(|path| {
                path.is_file()
                    && path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| {
                            extension.eq_ignore_ascii_case("mid")
                                || extension.eq_ignore_ascii_case("midi")
                        })
            });
        if let Some(path) = cli_file {
            let path = path.to_string_lossy().into_owned();
            if let Some(playlist) = view.config.current_playlist_mut() {
                playlist.add_file(path.clone());
            }
            view.load_track(path, false, cx);
        } else if let Some(path) = restored {
            view.load_track(path, false, cx);
        }
        if channels_changed {
            view.save_config_quiet(cx);
        }
        if let Some(notice) = first_notice {
            view.toast(ToastKind::Warning, notice, cx);
        }
        if !view.config.last_file.as_deref().is_some_and(|p| view.loaded_path.as_deref() == Some(p)) {
            // 上次文件已不存在：清掉旧路径，避免每次启动重复尝试。
            if view.config.last_file.is_some() && view.loaded_path.is_none() {
                view.config.last_file = None;
                view.save_config_quiet(cx);
            }
        }
        view.sync_binding_input(window, cx);
        view.sync_playlist_combo(window, cx);
        view.ensure_channel_controls(window, cx);
        view.sync_window_combos(window, cx);

        // 33ms 轮询引擎与网络时钟；只在数据变化时请求重绘。
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                if this
                    .update_in(cx, |this, window, cx| this.poll_runtime(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        view
    }

    /// Whether a playlist entry can be loaded in the current environment.
    /// The Web build has no file system; imported MIDI bytes are parsed into
    /// `midi_cache` under a display-only virtual path.
    fn track_available(&self, path: &str) -> bool {
        #[cfg(target_family = "wasm")]
        {
            self.midi_cache.contains_key(path)
        }
        #[cfg(not(target_family = "wasm"))]
        {
            Path::new(path).is_file()
        }
    }

    /// 可播放（非空）音轨的真实 MIDI 索引，按原始顺序排列。
    /// 动态通道数量与自动通道绑定只使用这些音轨；空音轨仍会显示在音轨下拉中（灰色且不可选）。
    fn playable_track_indices(&self) -> Vec<usize> {
        self.midi
            .as_ref()
            .map(|midi| {
                midi.tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| track.note_count > 0)
                    .map(|(index, _)| index)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// 当前曲目显示的通道数：可播放音轨数 + 一个「全部音轨」通道。
    fn visible_channel_count(&self) -> usize {
        if self.midi.is_some() {
            self.playable_track_indices().len() + 1
        } else {
            1
        }
    }

    /// 送入播放引擎的通道仅为当前曲目实际显示的通道；
    /// 配置中保留的更多通道（旧曲目/较长曲目留下的设置）不会参与本次播放。
    fn active_channels(&self) -> Vec<ChannelConfig> {
        let count = self.visible_channel_count();
        self.config.channels.iter().take(count).cloned().collect()
    }

    /// 将当前曲目的通道布局同步为「全部音轨 + 每个可播放音轨一个通道」：
    /// 0 号通道固定为全部音轨，1..=N 号通道依次绑定到升序的非空音轨。
    /// 通道配置数组只增不减，以便切换回较长曲目时复用已配置的窗口/移调。
    fn sync_channels_for_midi(&mut self) {
        let track_indices = self.playable_track_indices();
        let needed = track_indices.len() + 1;
        if self.config.channels.is_empty() {
            self.config.channels.push(ChannelConfig {
                enabled: true,
                ..ChannelConfig::default()
            });
        }
        while self.config.channels.len() < needed {
            let window = self.config.channels[0].window.clone();
            self.config.channels.push(ChannelConfig {
                window,
                ..ChannelConfig::default()
            });
        }
        self.config.channels[0].track = None;
        for (slot, track_index) in track_indices.iter().enumerate() {
            if let Some(channel) = self.config.channels.get_mut(slot + 1) {
                channel.track = Some(*track_index);
            }
        }
    }

    fn track_combo_items(&self) -> Vec<TrackComboItem> {
        let mut items = vec![TrackComboItem::all_tracks()];
        if let Some(midi) = &self.midi {
            for (index, track) in midi.tracks.iter().enumerate() {
                items.push(TrackComboItem {
                    value: Some(index),
                    title: format!(
                        "{:02} · {}（{} 音符）",
                        index + 1,
                        crate::theme::truncate(&track.display_name(index), 22),
                        track.note_count
                    )
                    .into(),
                    empty: track.note_count == 0,
                });
            }
        }
        items
    }

    fn track_combo_labels(&self) -> Vec<String> {
        self.track_combo_items()
            .into_iter()
            .map(|item| item.title.to_string())
            .collect()
    }

    /// 同步播放列表 Combobox 的选项（名称、曲目数）与当前选中项。
    fn sync_playlist_combo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items: Vec<PlaylistComboItem> = self
            .config
            .playlists
            .iter()
            .enumerate()
            .map(|(index, playlist)| PlaylistComboItem {
                value: index,
                title: playlist.name.clone().into(),
                count: playlist.files.len(),
            })
            .collect();
        let snapshot: Vec<(String, usize)> = items
            .iter()
            .map(|item| (item.title.to_string(), item.count))
            .collect();
        if snapshot != self.combo_playlist_snapshot {
            self.playlist_combo.update(cx, |state, cx| {
                state.set_items(SearchableVec::new(items), window, cx);
            });
            self.combo_playlist_snapshot = snapshot;
        }
        let current = self.config.current_playlist;
        if self.config.playlists.get(current).is_some()
            && self.playlist_combo.read(cx).selected_value() != Some(current)
        {
            self.playlist_combo.update(cx, |state, cx| {
                state.set_selected_values(std::slice::from_ref(&current), window, cx);
            });
        }
    }

    fn window_combo_items(&self, channel_index: usize) -> Vec<WindowComboItem> {
        let mut items = vec![WindowComboItem::foreground()];
        items.extend(self.windows.iter().map(WindowComboItem::from_window));
        if let Some(target) = self
            .config
            .channels
            .get(channel_index)
            .and_then(|channel| channel.window.as_ref())
        {
            if resolved_window(target, &self.windows).is_none() {
                items.push(WindowComboItem::pending(target));
            }
        }
        items
    }

    fn window_combo_value(&self, channel_index: usize) -> String {
        match self
            .config
            .channels
            .get(channel_index)
            .and_then(|channel| channel.window.as_ref())
        {
            None => "none".to_string(),
            Some(target) => resolved_window(target, &self.windows)
                .map(|window| window_combo_key(&window))
                .unwrap_or_else(|| window_pending_key(target)),
        }
    }

    fn sync_window_combos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let channel_count = self.config.channels.len();
        let items_by_channel: Vec<Vec<WindowComboItem>> = (0..channel_count)
            .map(|index| self.window_combo_items(index))
            .collect();
        let signatures: Vec<Vec<(String, String, String)>> = items_by_channel
            .iter()
            .map(|items| {
                items
                    .iter()
                    .map(|item| {
                        (
                            item.value.clone(),
                            item.title.to_string(),
                            item.subtitle.to_string(),
                        )
                    })
                    .collect()
            })
            .collect();
        if signatures != self.combo_window_snapshot {
            for (combo, items) in self.window_combos.iter().zip(items_by_channel.iter()) {
                combo.update(cx, |state, cx| {
                    state.set_items(SearchableVec::new(items.clone()), window, cx);
                });
            }
            self.combo_window_snapshot = signatures;
        }
        let desired: Vec<String> = (0..channel_count)
            .map(|index| self.window_combo_value(index))
            .collect();
        for (combo, value) in self.window_combos.iter().zip(desired.into_iter()) {
            if combo.read(cx).selected_value().as_deref() != Some(value.as_str()) {
                combo.update(cx, |state, cx| {
                    state.set_selected_values(std::slice::from_ref(&value), window, cx);
                });
            }
        }
    }

    /// MIDI 载入/卸载后刷新 Combobox 的选项；任何程序性选择变化都同步回当前通道配置。
    fn sync_track_combos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let items = self.track_combo_items();
        let signature: Vec<String> = items.iter().map(|item| item.title.to_string()).collect();
        if signature != self.combo_track_labels {
            for combo in &self.track_combos {
                combo.update(cx, |state, cx| {
                    state.set_items(SearchableVec::new(items.clone()), window, cx);
                });
            }
            self.combo_track_labels = signature;
        }
        let desired: Vec<Option<usize>> = self
            .config
            .channels
            .iter()
            .map(|channel| {
                channel
                    .track
                    .filter(|index| items.iter().any(|item| item.value == Some(*index)))
            })
            .collect();
        for (combo, value) in self.track_combos.iter().zip(desired.into_iter()) {
            if combo.read(cx).selected_value() != Some(value) {
                combo.update(cx, |state, cx| {
                    state.set_selected_values(std::slice::from_ref(&value), window, cx);
                });
            }
        }
    }

    /// 曲目轨道数增加后，为新增通道补齐自己的输入框、下拉框及事件订阅。
    /// 通道数组只增不减，因此这些控件会一直保留，切回较长曲目时可复用原设置。
    fn ensure_channel_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        while self.transpose_inputs.len() < self.config.channels.len() {
            let index = self.transpose_inputs.len();
            let value = self.config.channels[index].transpose;
            let input = cx.new(|cx| {
                InputState::new(window, cx)
                    .min(-24.0)
                    .max(24.0)
                    .step(1.0)
                    .default_value(value.to_string())
            });
            let subscription = cx.subscribe_in(
                &input,
                window,
                move |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        let raw = input.read(cx).value().to_string();
                        if let Ok(parsed) = raw.trim().parse::<i32>() {
                            let next = parsed.clamp(-24, 24);
                            let changed = this
                                .config
                                .channels
                                .get(index)
                                .is_some_and(|channel| channel.transpose != next);
                            if changed {
                                this.config.channels[index].transpose = next;
                                this.apply_channels(cx);
                            }
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        let value = this
                            .config
                            .channels
                            .get(index)
                            .map(|channel| channel.transpose)
                            .unwrap_or(0);
                        input.update(cx, |state, cx| {
                            state.set_value(value.to_string(), window, cx);
                        });
                    }
                    _ => {}
                },
            );
            self.transpose_inputs.push(input);
            self._subscriptions.push(subscription);
        }

        let mut track_combo_added = false;
        while self.track_combos.len() < self.config.channels.len() {
            let index = self.track_combos.len();
            let combo = cx.new(|cx| {
                ComboboxState::new(
                    SearchableVec::new(vec![TrackComboItem::all_tracks()]),
                    Vec::new(),
                    window,
                    cx,
                )
            });
            let subscription = cx.subscribe(
                &combo,
                move |this, _, event: &ComboboxEvent<SearchableVec<TrackComboItem>>, cx| {
                    let ComboboxEvent::Change(values) = event else {
                        return;
                    };
                    let Some(value) = values.first() else {
                        return;
                    };
                    let track = *value;
                    if this
                        .config
                        .channels
                        .get(index)
                        .is_some_and(|channel| channel.track != track)
                    {
                        this.choose_track(index, track, cx);
                    }
                },
            );
            self.track_combos.push(combo);
            self._subscriptions.push(subscription);
            track_combo_added = true;
        }
        if track_combo_added {
            self.combo_track_labels.clear();
        }

        while self.window_combos.len() < self.config.channels.len() {
            let index = self.window_combos.len();
            let combo = cx.new(|cx| {
                ComboboxState::new(
                    SearchableVec::new(vec![WindowComboItem::foreground()]),
                    Vec::new(),
                    window,
                    cx,
                )
                .searchable(true)
            });
            let subscription = cx.subscribe(
                &combo,
                move |this, _, event: &ComboboxEvent<SearchableVec<WindowComboItem>>, cx| {
                    let ComboboxEvent::Change(values) = event else {
                        return;
                    };
                    let Some(value) = values.first() else {
                        return;
                    };
                    if value == "none" {
                        if this
                            .config
                            .channels
                            .get(index)
                            .is_some_and(|channel| channel.window.is_some())
                        {
                            this.choose_window(index, None, cx);
                        }
                    } else if let Some(window) = this
                        .windows
                        .iter()
                        .find(|window| window_combo_key(window) == *value)
                        .cloned()
                    {
                        let unchanged = this
                            .config
                            .channels
                            .get(index)
                            .and_then(|channel| channel.window.as_ref())
                            .is_some_and(|target| {
                                target.hwnd == window.hwnd && target.pid == window.pid
                            });
                        if !unchanged {
                            this.choose_window(index, Some(&window), cx);
                        }
                    }
                },
            );
            self.window_combos.push(combo);
            self._subscriptions.push(subscription);
        }
    }

    fn poll_runtime(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            self.engine.web_tick();
            self.poll_web_midi_imports(cx);
            self.poll_web_ai_events(cx);
        }
        self.ensure_channel_controls(window, cx);
        let mut redraw = false;
        if self.poll_ai_editor() {
            redraw = true;
        }
        let snapshot = self.engine.snapshot();
        if snapshot != self.snapshot {
            redraw = true;
        }
        if snapshot.completion_seq != self.last_completion_seq {
            self.last_completion_seq = snapshot.completion_seq;
            self.snapshot = snapshot.clone();
            redraw = true;
            self.handle_completion(cx);
        } else {
            self.snapshot = snapshot;
        }

        let audition_error = self.snapshot.audition_error.clone();
        if audition_error != self.last_audition_error {
            self.last_audition_error = audition_error.clone();
            if let Some(error) = audition_error {
                self.toast(
                    ToastKind::Error,
                    format!("试听模式开启失败：{error}"),
                    cx,
                );
            }
            redraw = true;
        }

        // GPUI Kit Slider 是进度显示与拖动的唯一来源：播放线程前进时同步滑块值。
        let duration = self
            .midi
            .as_ref()
            .map(|midi| midi.length)
            .unwrap_or(0.0);
        if duration > 0.0 && !self.progress_dragging {
            let target = (self.snapshot.current_time / duration).clamp(0.0, 1.0) as f32;
            let current = self.progress_slider.read(cx).value().end();
            if (current - target).abs() > 0.0005 {
                self.progress_slider.update(cx, |state, cx| {
                    state.set_value(target, window, cx);
                });
            }
        }
        // 未启用 AB 时把范围滑块复位为整首，避免下次调整时从历史区间开始。
        if self.ab_a.is_none() {
            let needs_reset = match self.ab_slider.read(cx).value() {
                SliderValue::Range(start, end) => {
                    (start - 0.0).abs() > 0.0005 || (end - 1.0).abs() > 0.0005
                }
                SliderValue::Single(_) => true,
            };
            if needs_reset {
                self.ab_slider.update(cx, |state, cx| {
                    state.set_value((0.0_f32, 1.0_f32), window, cx);
                });
            }
        }
        self.sync_track_combos(window, cx);
        self.sync_playlist_combo(window, cx);
        self.sync_window_combos(window, cx);

        let ntp = NtpClock::global().snapshot();
        if ntp.synced != self.ntp.synced
            || ntp.syncing != self.ntp.syncing
            || ntp.last_sync_unix_ms != self.ntp.last_sync_unix_ms
            || ntp.last_error != self.ntp.last_error
        {
            self.ntp = ntp;
            redraw = true;
        }

        let second = (NtpClock::global().now_unix_ms() / 1000.0) as i64;
        if second != self.last_second {
            self.last_second = second;
            redraw = true;
        }

        if self.snapshot.status != EngineStatus::Scheduled && self.schedule_original_target_ms.is_some()
        {
            self.schedule_original_target_ms = None;
            redraw = true;
        }

        let hotkey_registered = self.hotkey.is_registered();
        let hotkey_error = self.hotkey.error();
        if hotkey_registered != self.hotkey_registered || hotkey_error != self.hotkey_error {
            self.hotkey_registered = hotkey_registered;
            self.hotkey_error = hotkey_error;
            redraw = true;
        }

        if self.toast.as_ref().is_some_and(|toast| Instant::now() >= toast.expires_at) {
            self.toast = None;
            redraw = true;
        }

        let now = Instant::now();
        if now.duration_since(self.last_window_scan) >= Duration::from_secs(3) {
            self.last_window_scan = now;
            if self.rescan_windows(cx) {
                redraw = true;
            }
        }
        #[cfg(not(target_family = "wasm"))]
        if self.poll_ai_native(cx) {
            redraw = true;
        }
        if self.poll_online(window, cx) {
            redraw = true;
        }

        if redraw || self.snapshot.status == EngineStatus::Playing {
            cx.notify();
        }
    }

    #[cfg(target_family = "wasm")]
    fn poll_web_midi_imports(&mut self, cx: &mut Context<Self>) {
        let files = crate::web::take_pending_midi_imports();
        if !files.is_empty() {
            self.import_web_midi_files(files, cx);
        }
    }

    #[cfg(target_family = "wasm")]
    fn import_web_midi_files(
        &mut self,
        files: Vec<(String, Vec<u8>)>,
        cx: &mut Context<Self>,
    ) {
        let mut added = Vec::new();
        let mut errors = Vec::new();
        for (raw_name, bytes) in files {
            let name = raw_name
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(raw_name.as_str())
                .trim()
                .to_owned();
            let extension = Path::new(&name)
                .extension()
                .and_then(|ext| ext.to_str())
                .map(str::to_ascii_lowercase);
            if name.is_empty()
                || !matches!(extension.as_deref(), Some("mid") | Some("midi"))
            {
                errors.push(format!(
                    "{}：不是 MIDI 文件",
                    if name.is_empty() { "未命名文件" } else { name.as_str() }
                ));
                continue;
            }

            let mut path = format!("Web MIDI/{name}");
            let mut counter = 2usize;
            let stem = Path::new(&name)
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("track")
                .to_owned();
            let ext = Path::new(&name)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("mid")
                .to_owned();
            while self.midi_cache.contains_key(&path) {
                path = format!("Web MIDI/{stem} ({counter}).{ext}");
                counter += 1;
            }

            match MidiFile::from_bytes(&bytes, name.clone()) {
                Ok(midi) => {
                    self.midi_cache.insert(path.clone(), Arc::new(midi));
                    if let Some(playlist) =
                        self.config.playlists.get_mut(self.config.current_playlist)
                    {
                        playlist.add_file(path.clone());
                    }
                    added.push(path);
                }
                Err(error) => errors.push(format!("{name}：{}", short_error(&error))),
            }
        }

        if added.is_empty() {
            if let Some(error) = errors.first() {
                self.toast(
                    ToastKind::Error,
                    format!("无法导入 MIDI：{error}"),
                    cx,
                );
            }
            return;
        }

        let count = added.len();
        if self.loaded_path.is_none() {
            let first = added[0].clone();
            self.load_track(first, false, cx);
        } else {
            self.selected_track = self.current_loaded_position();
        }
        self.save_config_quiet(cx);
        if errors.is_empty() {
            self.toast(
                ToastKind::Success,
                format!("已导入 {count} 首 MIDI 曲目"),
                cx,
            );
        } else {
            self.toast(
                ToastKind::Warning,
                format!(
                    "已导入 {count} 首，另有 {} 个文件无法读取",
                    errors.len()
                ),
                cx,
            );
        }
        cx.notify();
    }

    fn start_ai_song_upload(&mut self, cx: &mut Context<Self>) {
        if matches!(self.ai_transcription, AiTranscriptionState::Working { .. }) {
            return;
        }
        #[cfg(target_family = "wasm")]
        {
            crate::web::choose_ai_song();
            cx.notify();
        }
        #[cfg(not(target_family = "wasm"))]
        {
            self.choose_native_ai_song(cx);
        }
    }

    fn set_ai_device(&mut self, device: AiDevice, cx: &mut Context<Self>) {
        if self.config.ai_device != device {
            self.config.ai_device = device;
            self.save_config_quiet(cx);
            cx.notify();
        }
    }

    fn set_ai_model_size(&mut self, model: AiModelSize, cx: &mut Context<Self>) {
        if self.config.ai_model != model {
            self.config.ai_model = model;
            self.save_config_quiet(cx);
            cx.notify();
        }
    }

    fn set_ai_keep_backend_in_memory(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if self.config.ai_keep_backend_in_memory != enabled {
            self.config.ai_keep_backend_in_memory = enabled;
            #[cfg(not(target_family = "wasm"))]
            ai_native::set_keep_backend_resident(enabled);
            self.save_config_quiet(cx);
            self.toast(
                ToastKind::Info,
                if enabled {
                    "已开启：转换完成后保留 MuScriptor 后台内存"
                } else {
                    "已关闭：空闲的 MuScriptor 后台已释放"
                },
                cx,
            );
            cx.notify();
        }
    }

    fn ai_step_back(&mut self, cx: &mut Context<Self>) {
        match self.ai_transcription.clone() {
            AiTranscriptionState::Idle => {}
            AiTranscriptionState::Selected { .. }
            | AiTranscriptionState::Working { .. }
            | AiTranscriptionState::Failed { .. } => {
                self.stop_ai_preview_playback();
                #[cfg(target_family = "wasm")]
                {
                    crate::web::cancel_ai_transcription();
                    let _ = crate::web::take_web_ai_events();
                }
                self.ai_native_rx = None;
                self.ai_native_source_path = None;
                self.ai_edit = None;
                self.ai_transcription = AiTranscriptionState::Idle;
                cx.notify();
            }
            AiTranscriptionState::Adjusting { source_name, .. } => {
                self.stop_ai_preview_playback();
                self.ai_edit = None;
                self.ai_transcription = AiTranscriptionState::Selected { source_name };
                cx.notify();
            }
            AiTranscriptionState::Ready {
                source_name,
                midi_name,
                midi_path,
                note_count,
                duration,
                added_to,
            } => {
                self.stop_ai_preview_playback();
                if self.ai_edit.is_none() {
                    let Some(midi) = self.midi_cache.get(&midi_path).cloned() else {
                        self.toast(ToastKind::Error, "找不到待调整的 MIDI 草稿", cx);
                        return;
                    };
                    self.ai_edit = Some(ai_editor::AiEditorState::new(
                        midi_path.clone(),
                        midi.bpm,
                        midi.time_signature,
                        midi.tracks.len(),
                    ));
                }
                self.ai_transcription = AiTranscriptionState::Adjusting {
                    source_name,
                    midi_name,
                    midi_path,
                    note_count,
                    duration,
                    added_to,
                };
                cx.notify();
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn choose_native_ai_song(&mut self, cx: &mut Context<Self>) {
        // Async file dialog: a blocking Windows file picker would run a nested message
        // loop inside GPUI's update callback.
        cx.spawn(async move |this, cx| {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("选择要识别的歌曲")
                .add_filter(
                    "音频文件",
                    &[
                        "mp3", "wav", "ogg", "flac", "m4a", "aac", "aiff", "aif", "caf",
                        "mp4", "mov", "mkv", "webm",
                    ],
                )
                .pick_file()
                .await;
            let Some(file) = picked else { return };
            let path = file.path().to_path_buf();
            let _ = this.update(cx, |this, cx| {
                this.select_native_ai_audio(path, cx)
            });
        })
        .detach();
    }

    #[cfg(not(target_family = "wasm"))]
    fn select_native_ai_audio(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if matches!(self.ai_transcription, AiTranscriptionState::Working { .. }) {
            return;
        }
        let Some(source_name) = path
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
        else {
            self.toast(ToastKind::Error, "无法读取所选音频的文件名", cx);
            return;
        };
        self.ai_native_source_path = Some(path);
        self.ai_native_rx = None;
        self.ai_edit = None;
        self.ai_transcription = AiTranscriptionState::Selected { source_name };
        cx.notify();
    }

    fn start_ai_conversion(&mut self, cx: &mut Context<Self>) {
        if matches!(self.ai_transcription, AiTranscriptionState::Working { .. })
            || !matches!(
                self.ai_transcription,
                AiTranscriptionState::Selected { .. } | AiTranscriptionState::Failed { .. }
            )
        {
            return;
        }
        #[cfg(target_family = "wasm")]
        {
            crate::web::start_ai_transcription();
            cx.notify();
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let Some(path) = self.ai_native_source_path.clone() else {
                self.toast(ToastKind::Warning, "请先上传音频文件", cx);
                self.ai_transcription = AiTranscriptionState::Idle;
                cx.notify();
                return;
            };
            let source_name = match &self.ai_transcription {
                AiTranscriptionState::Selected { source_name }
                | AiTranscriptionState::Failed {
                    source_name: Some(source_name),
                    ..
                } => source_name.clone(),
                _ => path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(str::to_owned)
                    .unwrap_or_else(|| "歌曲".to_string()),
            };
            self.spawn_native_ai_transcription(path, source_name, cx);
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn spawn_native_ai_transcription(
        &mut self,
        path: PathBuf,
        source_name: String,
        cx: &mut Context<Self>,
    ) {
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .map(str::trim)
            .filter(|stem| !stem.is_empty())
            .unwrap_or("AI 歌曲");
        let midi_name = format!("{stem} (AI).mid");
        let (sender, receiver) = mpsc::channel();
        self.ai_native_rx = Some(receiver);
        let model = self.config.ai_model;
        let device = self.config.ai_device;
        self.ai_transcription = AiTranscriptionState::Working {
            source_name: source_name.clone(),
            stage: "正在准备 MuScriptor 后台…".to_string(),
            progress: 0.0,
        };
        let worker_path = path.clone();
        let spawned = std::thread::Builder::new()
            .name("go-midi-ai".to_string())
            .spawn(move || {
                ai_native::transcribe_file(&worker_path, midi_name, sender, model, device);
            });
        if let Err(error) = spawned {
            self.ai_native_rx = None;
            self.ai_transcription = AiTranscriptionState::Failed {
                source_name: Some(source_name),
                message: format!("无法启动 AI 识别线程：{error}"),
            };
        }
        cx.notify();
    }

    fn finish_ai_transcription(
        &mut self,
        midi_name: String,
        bytes: &[u8],
        cx: &mut Context<Self>,
    ) {
        let source_name = match &self.ai_transcription {
            AiTranscriptionState::Working { source_name, .. } => source_name.clone(),
            _ => "歌曲".to_string(),
        };
        match MidiFile::from_bytes(bytes, midi_name.clone()) {
            Ok(mut midi) => {
                if midi.total_notes == 0 {
                    self.ai_transcription = AiTranscriptionState::Failed {
                        source_name: Some(source_name),
                        message: "MuScriptor 没有识别到可用的音符，请尝试换一首更清晰的音频。"
                            .to_string(),
                    };
                    cx.notify();
                    return;
                }
                midi.remove_empty_tracks();
                #[cfg(not(target_family = "wasm"))]
                let cleaned_bytes = ai_editor::encode_adjusted_midi(
                    &midi,
                    midi.bpm,
                    midi.time_signature,
                );
                let midi = Arc::new(midi);
                #[cfg(target_family = "wasm")]
                let (midi_name, midi_path) = {
                    let mut midi_path = format!("AI MIDI/{midi_name}");
                    if self.midi_cache.contains_key(&midi_path) {
                        let stem = Path::new(&midi_name)
                            .file_stem()
                            .and_then(|stem| stem.to_str())
                            .unwrap_or("AI 歌曲");
                        let extension = Path::new(&midi_name)
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .unwrap_or("mid");
                        let mut counter = 2usize;
                        loop {
                            let candidate = format!("AI MIDI/{stem} ({counter}).{extension}");
                            if !self.midi_cache.contains_key(&candidate) {
                                midi_path = candidate;
                                break;
                            }
                            counter += 1;
                        }
                    }
                    (midi_name, midi_path)
                };
                #[cfg(not(target_family = "wasm"))]
                let (midi_name, midi_path) =
                    match self.write_ai_midi_to_disk(&midi_name, &cleaned_bytes) {
                    Ok((midi_name, midi_path)) => (midi_name, midi_path),
                    Err(error) => {
                        self.ai_transcription = AiTranscriptionState::Failed {
                            source_name: Some(source_name),
                            message: error,
                        };
                        return;
                    }
                };
                let note_count = midi.total_notes;
                let duration = midi.length;
                let bpm = midi.bpm;
                let time_signature = midi.time_signature;
                let track_count = midi.tracks.len();
                self.midi_cache.insert(midi_path.clone(), midi);
                if !self
                    .config
                    .ai_generated_files
                    .iter()
                    .any(|path| path == &midi_path)
                {
                    self.config.ai_generated_files.push(midi_path.clone());
                    self.save_config_quiet(cx);
                }
                self.ai_edit = Some(ai_editor::AiEditorState::new(
                    midi_path.clone(),
                    bpm,
                    time_signature,
                    track_count,
                ));
                self.ai_transcription = AiTranscriptionState::Adjusting {
                    source_name,
                    midi_name,
                    midi_path,
                    note_count,
                    duration,
                    added_to: None,
                };
                self.toast(
                    ToastKind::Success,
                    format!("MIDI 已生成 · {note_count} 个音符"),
                    cx,
                );
            }
            Err(error) => {
                self.ai_transcription = AiTranscriptionState::Failed {
                    source_name: Some(source_name),
                    message: format!("生成的 MIDI 无法读取：{}", short_error(&error)),
                };
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn write_ai_midi_to_disk(
        &self,
        midi_name: &str,
        bytes: &[u8],
    ) -> Result<(String, String), String> {
        let directory = self
            .config_store
            .path
            .parent()
            .map(|parent| parent.join("midishow"))
            .unwrap_or_else(|| PathBuf::from("midishow"));
        std::fs::create_dir_all(&directory)
            .map_err(|error| format!("无法创建 midishow 文件夹：{error}"))?;
        let stem = Path::new(midi_name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("AI 歌曲");
        let extension = Path::new(midi_name)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("mid");
        let mut candidate = directory.join(midi_name);
        let mut counter = 2usize;
        while candidate.exists()
            || self
                .midi_cache
                .contains_key(candidate.to_string_lossy().as_ref())
        {
            candidate = directory.join(format!("{stem} ({counter}).{extension}"));
            counter += 1;
        }
        std::fs::write(&candidate, bytes)
            .map_err(|error| format!("无法写入 midishow：{}（{error}）", candidate.display()))?;
        let name = candidate
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(midi_name)
            .to_string();
        Ok((name, candidate.to_string_lossy().into_owned()))
    }

    fn fail_ai_transcription(&mut self, message: String, cx: &mut Context<Self>) {
        let source_name = match &self.ai_transcription {
            AiTranscriptionState::Working { source_name, .. } => Some(source_name.clone()),
            _ => None,
        };
        self.ai_transcription = AiTranscriptionState::Failed {
            source_name,
            message,
        };
        cx.notify();
    }

    #[cfg(target_family = "wasm")]
    fn poll_web_ai_events(&mut self, cx: &mut Context<Self>) {
        use crate::web::WebAiEvent;

        let events = crate::web::take_web_ai_events();
        if events.is_empty() {
            return;
        }
        for event in events {
            match event {
                WebAiEvent::Selected { name } => {
                    self.ai_edit = None;
                    self.ai_transcription =
                        AiTranscriptionState::Selected { source_name: name };
                }
                WebAiEvent::Started { name } => {
                    self.ai_transcription = AiTranscriptionState::Working {
                        source_name: name,
                        stage: "准备音频…".to_string(),
                        progress: 0.0,
                    };
                }
                WebAiEvent::Progress { value, stage } => {
                    if let AiTranscriptionState::Working {
                        stage: current_stage,
                        progress,
                        ..
                    } = &mut self.ai_transcription
                    {
                        *progress = value;
                        *current_stage = stage;
                    }
                }
                WebAiEvent::Done { midi_name, bytes } => {
                    self.finish_ai_transcription(midi_name, &bytes, cx);
                }
                WebAiEvent::Failed { message } => {
                    self.fail_ai_transcription(message, cx);
                }
            }
        }
        cx.notify();
    }

    #[cfg(not(target_family = "wasm"))]
    fn poll_ai_native(&mut self, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        loop {
            let Some(receiver) = self.ai_native_rx.as_ref() else {
                break;
            };
            match receiver.try_recv() {
                Ok(NativeAiEvent::Progress { stage, progress }) => {
                    if let AiTranscriptionState::Working {
                        stage: current_stage,
                        progress: current_progress,
                        ..
                    } = &mut self.ai_transcription
                    {
                        *current_stage = stage;
                        *current_progress = progress.clamp(0.0, 1.0);
                        changed = true;
                    }
                }
                Ok(NativeAiEvent::Done { midi_name, bytes }) => {
                    self.ai_native_rx = None;
                    self.finish_ai_transcription(midi_name, &bytes, cx);
                    changed = true;
                    break;
                }
                Ok(NativeAiEvent::Failed { message }) => {
                    self.ai_native_rx = None;
                    self.fail_ai_transcription(message, cx);
                    changed = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.ai_native_rx = None;
                    if matches!(self.ai_transcription, AiTranscriptionState::Working { .. }) {
                        self.fail_ai_transcription("AI 识别任务异常中断".to_string(), cx);
                        changed = true;
                    }
                    break;
                }
            }
        }
        changed
    }

    fn add_ai_generated_to_playlist(
        &mut self,
        playlist_index: usize,
        cx: &mut Context<Self>,
    ) {
        let Some((path, midi_name)) = (match &self.ai_transcription {
            AiTranscriptionState::Ready {
                midi_path,
                midi_name,
                ..
            } => Some((midi_path.clone(), midi_name.clone())),
            _ => None,
        }) else {
            return;
        };
        let Some(playlist_name) = self
            .config
            .playlists
            .get(playlist_index)
            .map(|playlist| playlist.name.clone())
        else {
            self.toast(ToastKind::Warning, "目标播放列表不存在", cx);
            return;
        };
        let added = self.config.playlists[playlist_index].add_file(path.clone());
        if playlist_index == self.config.current_playlist {
            self.load_track(path.clone(), false, cx);
        }
        if let AiTranscriptionState::Ready { added_to, .. } = &mut self.ai_transcription {
            *added_to = Some(playlist_name.clone());
        }
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Success,
            if added {
                format!("已加入播放列表「{playlist_name}」：{midi_name}")
            } else {
                format!("播放列表「{playlist_name}」已包含：{midi_name}")
            },
            cx,
        );
        cx.notify();
    }

    fn start_online_search(&mut self, cx: &mut Context<Self>) {
        let query = self.online_search_input.read(cx).value().trim().to_string();
        if query.is_empty() {
            self.toast(ToastKind::Warning, "请输入要搜索的 MIDI 关键词", cx);
            return;
        }
        self.begin_online_search(query, 1, cx);
    }

    fn search_online_page(&mut self, page: usize, cx: &mut Context<Self>) {
        let query = self.online_query.trim().to_string();
        if query.is_empty() || page == 0 {
            return;
        }
        self.begin_online_search(query, page, cx);
    }

    fn begin_online_search(&mut self, query: String, page: usize, cx: &mut Context<Self>) {
        self.online_request_seq = self.online_request_seq.wrapping_add(1);
        let request_id = self.online_request_seq;
        self.online_searching = true;
        self.online_error = None;
        self.online_query = query.clone();
        self.online_page = page;
        self.online_results.clear();
        #[cfg(target_family = "wasm")]
        {
            cx.spawn(async move |this, cx| {
                let result = online::web_search(&query, page).await;
                let _ = this.update(cx, |this, cx| {
                    if this.online_request_seq != request_id {
                        return;
                    }
                    this.online_searching = false;
                    match result {
                        Ok(items) => {
                            this.online_results = items;
                            this.online_error = None;
                        }
                        Err(error) => {
                            this.online_results.clear();
                            this.online_error = Some(error);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let (sender, receiver) = mpsc::channel();
            self.online_search_rx = Some(receiver);
            std::thread::spawn(move || {
                let result = online::search(&query, page);
                let _ = sender.send(SearchOutcome {
                    request_id,
                    query,
                    page,
                    result,
                });
            });
            cx.notify();
        }
    }

    fn start_online_download(
        &mut self,
        item: &OnlineMidi,
        playlist_index: usize,
        cx: &mut Context<Self>,
    ) {
        if self.online_downloading_id.is_some() {
            return;
        }
        #[cfg(target_family = "wasm")]
        {
            let Some(playlist_name) = self
                .config
                .playlists
                .get(playlist_index)
                .map(|playlist| playlist.name.clone())
            else {
                self.toast(ToastKind::Warning, "目标播放列表不存在", cx);
                return;
            };
            let item = item.clone();
            let title = item.display_title();
            let id = item.id.clone();
            self.online_downloading_id = Some(id);
            cx.spawn(async move |this, cx| {
                let result = online::web_download(&item).await;
                let _ = this.update(cx, |this, cx| {
                    this.online_downloading_id = None;
                    match result {
                        Ok((file_name, bytes)) => {
                            let path = format!("Web MIDI/{file_name}");
                            match MidiFile::from_bytes(&bytes, file_name) {
                                Ok(midi) => {
                                    this.midi_cache.insert(path.clone(), Arc::new(midi));
                                    let target_index = this
                                        .config
                                        .playlists
                                        .get(playlist_index)
                                        .filter(|playlist| playlist.name == playlist_name)
                                        .map(|_| playlist_index)
                                        .or_else(|| {
                                            this.config
                                                .playlists
                                                .iter()
                                                .position(|playlist| {
                                                    playlist.name == playlist_name
                                                })
                                        });
                                    if let Some(target_index) = target_index {
                                        let added = this.config.playlists[target_index]
                                            .add_file(path.clone());
                                        if target_index == this.config.current_playlist {
                                            this.load_track(path.clone(), false, cx);
                                            this.save_config_quiet(cx);
                                            this.toast(
                                                ToastKind::Success,
                                                if added {
                                                    format!(
                                                        "已下载并加入当前播放列表：{title}"
                                                    )
                                                } else {
                                                    format!("已下载：{title}")
                                                },
                                                cx,
                                            );
                                        } else {
                                            this.save_config_quiet(cx);
                                            this.toast(
                                                ToastKind::Success,
                                                format!(
                                                    "已下载到播放列表「{playlist_name}」：{title}"
                                                ),
                                                cx,
                                            );
                                        }
                                    } else {
                                        this.toast(
                                            ToastKind::Error,
                                            format!(
                                                "下载完成，但目标播放列表「{playlist_name}」已不存在；文件保存在 {path}"
                                            ),
                                            cx,
                                        );
                                    }
                                }
                                Err(error) => {
                                    this.show_download_error(
                                        format!("MIDI 无法解析：{}", short_error(&error)),
                                        cx,
                                    );
                                }
                            }
                        }
                        Err(error) => {
                            this.show_download_error(error, cx);
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
            let Some(playlist_name) = self
                .config
                .playlists
                .get(playlist_index)
                .map(|playlist| playlist.name.clone())
            else {
                self.toast(ToastKind::Warning, "目标播放列表不存在", cx);
                return;
            };
            let id = item.id.clone();
            let title = item.display_title();
            let item = item.clone();
            let download_dir = self
                .config_store
                .path
                .parent()
                .map(|parent| parent.join("midishow"))
                .unwrap_or_else(|| PathBuf::from("midishow"));
            self.online_downloading_id = Some(id);
            let (sender, receiver) = mpsc::channel();
            self.online_download_rx = Some(receiver);
            std::thread::spawn(move || {
                let result = online::download(&item, &download_dir);
                let _ = sender.send(DownloadOutcome {
                    id: item.id,
                    title,
                    playlist_index,
                    playlist_name,
                    result,
                });
            });
            cx.notify();
        }
    }

    fn poll_online(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let mut changed = false;
        if let Some(result) = self.online_search_rx.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok(outcome) => {
                    self.online_search_rx = None;
                    if outcome.request_id == self.online_request_seq {
                        self.online_searching = false;
                        match outcome.result {
                            Ok(items) => {
                                self.online_results = items;
                                self.online_error = None;
                            }
                            Err(error) => {
                                self.online_results.clear();
                                self.online_error = Some(error);
                            }
                        }
                        changed = true;
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.online_search_rx = None;
                    self.online_searching = false;
                    self.online_error = Some("搜索请求异常中断".to_string());
                    changed = true;
                }
            }
        }
        if let Some(result) = self.online_download_rx.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok(outcome) => {
                    self.online_download_rx = None;
                    self.online_downloading_id = None;
                    match outcome.result {
                        Ok(path) => {
                            let path = path.to_string_lossy().into_owned();
                            let target_index = self
                                .config
                                .playlists
                                .get(outcome.playlist_index)
                                .filter(|playlist| playlist.name == outcome.playlist_name)
                                .map(|_| outcome.playlist_index)
                                .or_else(|| {
                                    self.config
                                        .playlists
                                        .iter()
                                        .position(|playlist| playlist.name == outcome.playlist_name)
                                });
                            if let Some(target_index) = target_index {
                                let added = self.config.playlists[target_index]
                                    .add_file(path.clone());
                                if target_index == self.config.current_playlist {
                                    self.load_track(path.clone(), false, cx);
                                    self.save_config_quiet(cx);
                                    self.toast(
                                        ToastKind::Success,
                                        if added {
                                            format!(
                                                "已下载并加入当前播放列表：{}",
                                                outcome.title
                                            )
                                        } else {
                                            format!("已下载：{}", outcome.title)
                                        },
                                        cx,
                                    );
                                } else {
                                    self.save_config_quiet(cx);
                                    self.toast(
                                        ToastKind::Success,
                                        format!(
                                            "已下载到播放列表「{}」：{}",
                                            outcome.playlist_name, outcome.title
                                        ),
                                        cx,
                                    );
                                }
                            } else {
                                self.toast(
                                    ToastKind::Error,
                                    format!(
                                        "下载完成，但目标播放列表「{}」已不存在；文件保存在 {}",
                                        outcome.playlist_name, path
                                    ),
                                    cx,
                                );
                            }
                        }
                        Err(error) => {
                            self.show_download_error(window, cx, error);
                        }
                    }
                    changed = true;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    self.online_download_rx = None;
                    self.online_downloading_id = None;
                    self.show_download_error(window, cx, "下载请求异常中断");
                    changed = true;
                }
            }
        }
        changed
    }

    fn handle_completion(&mut self, cx: &mut Context<Self>) {
        match self.config.play_mode {
            PlayMode::Single => {
                self.toast(ToastKind::Info, "播放完成", cx);
            }
            PlayMode::SingleLoop => {
                self.engine.seek(0.0);
                self.engine.play();
                self.snapshot = self.engine.snapshot();
                cx.notify();
            }
            PlayMode::List | PlayMode::ListLoop | PlayMode::Random => {
                let in_current = self.loaded_path.as_ref().is_some_and(|loaded| {
                    self.config
                        .current_playlist()
                        .is_some_and(|playlist| playlist.files.iter().any(|file| file == loaded))
                });
                if in_current {
                    self.skip_track(1, cx);
                } else {
                    self.toast(ToastKind::Info, "曲目不在当前播放列表，自动切换已停止", cx);
                }
            }
        }
    }

    fn rescan_windows(&mut self, cx: &mut Context<Self>) -> bool {
        let windows = platform::enumerate_windows();
        let mut channels = self.config.channels.clone();
        let changed = resolve_channel_windows(&mut channels, &windows);
        let list_changed = windows != self.windows;
        self.windows = windows;
        if changed {
            self.config.channels = channels;
            self.engine.set_channels(self.active_channels());
            self.save_config_quiet(cx);
            self.toast(ToastKind::Info, "目标窗口列表已更新，通道绑定已自动恢复", cx);
        }
        changed || list_changed
    }

    pub fn toast(&mut self, kind: ToastKind, message: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(Toast {
            message: message.into(),
            kind,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
        cx.notify();
    }

    #[cfg(not(target_family = "wasm"))]
    fn show_download_error(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        detail: impl Into<String>,
    ) {
        let detail: String = detail.into();
        self.toast(ToastKind::Error, format!("下载失败：{detail}"), cx);
        window.open_alert_dialog(cx, move |alert, _, _| {
            alert
                .title("下载错误")
                .description(detail.clone())
                .centered()
                .ok_text("知道了")
                .on_ok(|_, _, _| true)
        });
    }

    #[cfg(target_family = "wasm")]
    fn show_download_error(&mut self, detail: impl Into<String>, cx: &mut Context<Self>) {
        self.toast(ToastKind::Error, format!("下载失败：{}", detail.into()), cx);
    }

    fn save_config(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.config_store.save(&self.config) {
            self.toast(ToastKind::Error, format!("保存配置失败：{error}"), cx);
        }
    }

    fn save_config_quiet(&mut self, _cx: &mut Context<Self>) {
        let _ = self.config_store.save(&self.config);
    }

    fn apply_channels(&mut self, cx: &mut Context<Self>) {
        self.engine.set_channels(self.active_channels());
        self.save_config(cx);
        cx.notify();
    }

    fn open_channel_config(&mut self, cx: &mut Context<Self>) {
        self.channels_config_open = true;
        cx.notify();
    }

    fn close_channel_config(&mut self, cx: &mut Context<Self>) {
        self.channels_config_open = false;
        cx.notify();
    }

    fn apply_options(&mut self, cx: &mut Context<Self>) {
        self.engine.set_options(self.config.options());
        self.save_config(cx);
        cx.notify();
    }

    // ───────────────────────── 播放与曲目 ─────────────────────────

    fn toggle_audition_mode(&mut self, cx: &mut Context<Self>) {
        let enabled = !self.snapshot.audition;
        let was_active = self.snapshot.status != EngineStatus::Idle;
        if was_active {
            self.engine.stop();
        }
        self.engine.set_audition_mode(enabled);
        self.snapshot = self.engine.snapshot();
        if enabled {
            self.toast(
                ToastKind::Info,
                if was_active {
                    "已开启试听模式并停止当前演奏 · 点击播放即可试听（不向游戏发送按键）"
                } else {
                    "试听模式已开启 · 点击播放即可通过内置 MIDI 播放器试听（不向游戏发送按键）"
                },
                cx,
            );
        } else {
            self.toast(ToastKind::Info, "试听模式已关闭 · 已恢复正常按键演奏", cx);
        }
        cx.notify();
    }

    pub fn toggle_playback_click(&mut self, cx: &mut Context<Self>) {
        if self.midi.is_none() {
            let first = self
                .config
                .current_playlist()
                .and_then(|playlist| {
                    playlist
                        .files
                        .iter()
                        .find(|path| self.track_available(path))
                        .cloned()
                });
            if let Some(path) = first {
                if self.load_track(path, false, cx) {
                    self.engine.play();
                }
            } else {
                self.toast(ToastKind::Info, "先导入一首 MIDI 曲目吧", cx);
            }
        } else if self.engine.snapshot().status == EngineStatus::Playing {
            self.engine.pause();
        } else {
            self.engine.play();
        }
        self.snapshot = self.engine.snapshot();
        cx.notify();
    }

    pub fn stop_playback(&mut self, cx: &mut Context<Self>) {
        self.engine.stop();
        self.snapshot = self.engine.snapshot();
        self.toast(ToastKind::Info, "已停止 · AB 循环点已保留", cx);
    }

    fn skip_track(&mut self, direction: i32, cx: &mut Context<Self>) {
        let files = self
            .config
            .current_playlist()
            .map(|playlist| playlist.files.clone())
            .unwrap_or_default();
        let count = files.len();
        if count == 0 {
            self.toast(ToastKind::Info, "当前播放列表为空", cx);
            return;
        }
        let current = self
            .loaded_path
            .as_ref()
            .and_then(|loaded| files.iter().position(|file| file == loaded));
        let candidates = navigate_candidates(
            self.config.play_mode,
            count,
            current,
            direction,
        );
        let mut attempted = 0usize;
        for index in candidates {
            attempted += 1;
            let path = files[index].clone();
            if !self.track_available(&path) {
                continue;
            }
            if self.load_track(path.clone(), false, cx) {
                self.engine.play();
                self.snapshot = self.engine.snapshot();
                self.toast(
                    ToastKind::Info,
                    format!("正在播放 · {}", file_stem(&path)),
                    cx,
                );
                return;
            }
            if attempted >= count {
                break;
            }
        }
        self.engine.stop();
        self.snapshot = self.engine.snapshot();
        self.toast(
            ToastKind::Warning,
            if direction > 0 {
                "播放列表已播完，或没有可播放的曲目"
            } else {
                "没有找到可播放的曲目"
            },
            cx,
        );
    }

    fn load_track(&mut self, path: String, autoplay: bool, cx: &mut Context<Self>) -> bool {
        if self.loaded_path.as_deref() == Some(path.as_str()) && self.midi.is_some() {
            self.selected_track = self.current_loaded_position();
            if autoplay {
                self.engine.play();
                self.snapshot = self.engine.snapshot();
                self.toast(ToastKind::Info, format!("正在播放 · {}", file_stem(&path)), cx);
            }
            cx.notify();
            return true;
        }
        let midi = if let Some(cached) = self.midi_cache.get(&path) {
            cached.clone()
        } else {
            match MidiFile::load(&path) {
                Ok(midi) => {
                    let midi = Arc::new(midi);
                    self.midi_cache.insert(path.clone(), midi.clone());
                    midi
                }
                Err(error) => {
                    self.toast(
                        ToastKind::Error,
                        format!("无法加载 {}：{}", file_stem(&path), short_error(&error)),
                        cx,
                    );
                    return false;
                }
            }
        };

        self.midi = Some(midi.clone());
        self.sync_channels_for_midi();
        self.engine.set_channels(self.active_channels());
        self.loaded_path = Some(path.clone());
        self.selected_track = self.current_loaded_position();
        self.config.last_file = Some(path.clone());
        self.ab_a = None;
        self.ab_b = None;
        self.ab_drag = None;
        self.scrubbing = false;
        self.progress_dragging = false;
        self.scrub_resume = false;
        self.engine.load_midi(midi);
        self.snapshot = self.engine.snapshot();
        self.last_completion_seq = self.snapshot.completion_seq;
        if autoplay {
            self.engine.play();
            self.snapshot = self.engine.snapshot();
        }
        self.save_config(cx);
        cx.notify();
        true
    }

    fn current_loaded_position(&self) -> Option<usize> {
        let loaded = self.loaded_path.as_ref()?;
        self.config
            .current_playlist()?
            .files
            .iter()
            .position(|file| file == loaded)
    }

    fn find_online_item_location(&self, item: &OnlineMidi) -> Option<(usize, usize)> {
        for (playlist_index, playlist) in self.config.playlists.iter().enumerate() {
            for (track_index, path) in playlist.files.iter().enumerate() {
                let stem = Path::new(path)
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .unwrap_or("");
                if online::playlist_file_matches(stem, item) {
                    return Some((playlist_index, track_index));
                }
            }
        }
        None
    }

    /// 点击「✓ 已下载」：切回当前内容、跳到所在播放列表，并选中/载入该曲目。
    fn jump_to_downloaded_track(
        &mut self,
        item: &OnlineMidi,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((playlist_index, track_index)) = self.find_online_item_location(item) else {
            self.toast(
                ToastKind::Warning,
                "未在播放列表中找到这首已下载的曲目",
                cx,
            );
            return;
        };
        self.active_tab = AppTab::Local;
        self.switch_playlist(playlist_index, window, cx);
        self.click_track_row(track_index, cx);
        self.track_scroll.scroll_to_item(track_index);
        cx.notify();
    }

    fn unload_current(&mut self, cx: &mut Context<Self>) {
        self.midi = None;
        self.sync_channels_for_midi();
        self.loaded_path = None;
        self.selected_track = None;
        self.ab_a = None;
        self.ab_b = None;
        self.ab_drag = None;
        self.scrubbing = false;
        self.progress_dragging = false;
        self.scrub_resume = false;
        self.config.last_file = None;
        self.engine.unload();
        self.snapshot = self.engine.snapshot();
        self.last_completion_seq = self.snapshot.completion_seq;
        self.save_config_quiet(cx);
        cx.notify();
    }

    pub fn import_midi_files(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            crate::web::choose_midi_files();
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
        // 必须使用异步文件对话框：同步的 IFileOpenDialog 会在 GPUI 的更新回调中启动嵌套
        // 消息循环，定时器再次借用 App 时会触发 RefCell already borrowed 并使程序退出。
        cx.spawn(async move |this, cx| {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("选择 MIDI 文件")
                .add_filter("MIDI 文件", &["mid", "midi"])
                .pick_files()
                .await;
            let Some(files) = picked else { return };
            let paths = files
                .into_iter()
                .map(|file| file.path().to_path_buf())
                .collect::<Vec<_>>();
            let _ = this.update(cx, |this, cx| this.import_midi_paths(paths, cx));
        })
        .detach();
        }
    }

    fn import_midi_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let mut added = Vec::new();
        for path in paths {
            let is_midi = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("midi"));
            if !is_midi {
                continue;
            }
            let path_string = path.to_string_lossy().into_owned();
            if let Some(playlist) = self.config.playlists.get_mut(self.config.current_playlist) {
                if playlist.add_file(path_string.clone()) {
                    added.push(path_string);
                }
            }
        }
        if added.is_empty() {
            self.toast(ToastKind::Warning, "没有新增 MIDI 文件（重复或格式不支持）", cx);
            return;
        }
        for path in &added {
            if !self
                .config
                .ai_generated_files
                .iter()
                .any(|known| known == path)
                && looks_like_legacy_ai_path(path)
            {
                self.config.ai_generated_files.push(path.clone());
            }
        }
        let count = added.len();
        self.save_config_quiet(cx);
        if self.loaded_path.is_none() {
            let first = added[0].clone();
            self.load_track(first, false, cx);
        } else {
            self.selected_track = self.current_loaded_position();
        }
        self.toast(ToastKind::Success, format!("已导入 {count} 首 MIDI 曲目"), cx);
        cx.notify();
    }

    pub fn export_keymap(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            self.toast(ToastKind::Warning, "Web 版暂不支持导出键位文件", cx);
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
        cx.spawn(async move |this, cx| {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("导出键位映射")
                .set_file_name("keymap.txt")
                .add_filter("键位文本", &["txt"])
                .save_file()
                .await;
            let Some(file) = picked else { return };
            let path = file.path().to_path_buf();
            let _ = this.update(cx, |this, cx| match this.keymap.save(&path) {
                Ok(()) => this.toast(
                    ToastKind::Success,
                    format!("键位已导出到 {}", path.display()),
                    cx,
                ),
                Err(error) => this.toast(ToastKind::Error, format!("导出失败：{error}"), cx),
            });
        })
        .detach();
        }
    }

    pub fn import_keymap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_family = "wasm")]
        {
            let _ = window;
            self.toast(ToastKind::Warning, "Web 版暂不支持导入键位文件", cx);
            return;
        }
        #[cfg(not(target_family = "wasm"))]
        {
        cx.spawn_in(window, async move |this, cx| {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("导入键位映射 (.txt)")
                .add_filter("键位文本", &["txt"])
                .pick_file()
                .await;
            let Some(file) = picked else { return };
            let source = file.path().to_path_buf();
            let _ = this.update_in(cx, |this, window, cx| {
                this.import_keymap_path(source, window, cx);
            });
        })
        .detach();
        }
    }

    fn import_keymap_path(&mut self, source: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(bytes) = std::fs::read(&source) else {
            self.toast(ToastKind::Error, "无法读取所选键位文件", cx);
            return;
        };
        let text = decode_text_bytes(&bytes);
        let Ok((map, stats)) = KeyMap::from_text(&text) else {
            self.toast(ToastKind::Error, "文件中没有有效的键位映射", cx);
            return;
        };
        if let Err(error) = std::fs::create_dir_all(&self.config_store.keymaps_dir) {
            self.toast(ToastKind::Error, format!("无法创建键位目录：{error}"), cx);
            return;
        }
        let base = source
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("自定义键位");
        let base = sanitize_filename(base);
        let mut filename = format!("{base}.txt");
        let mut counter = 2usize;
        while self.config_store.keymaps_dir.join(&filename).exists() {
            filename = format!("{base} ({counter}).txt");
            counter += 1;
        }
        let destination = self.config_store.keymaps_dir.join(&filename);
        if let Err(error) = std::fs::write(&destination, &bytes) {
            self.toast(ToastKind::Error, format!("无法保存键位文件：{error}"), cx);
            return;
        }
        let source_id = format!("keymaps/{filename}");
        let name = filename.trim_end_matches(".txt").to_owned();
        self.keymap = map;
        self.config.keymap_source = source_id;
        self.config.keymap_name = name.clone();
        self.custom_keymaps = discover_custom_keymaps(&self.config_store);
        self.engine.set_keymap(self.keymap.clone());
        self.sync_binding_input(window, cx);
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Success,
            format!("已导入键位方案「{name}」· {} 条有效映射", stats.valid),
            cx,
        );
    }

    fn select_keymap(
        &mut self,
        source: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let loaded = if let Some(map) = builtin_keymap(source) {
            Ok(map)
        } else {
            KeyMap::load(keymap_source_path(&self.config_store, source))
                .map(|(map, _)| map)
                .map_err(|error| error.to_string())
        };
        let map = match loaded {
            Ok(map) => map,
            Err(error) => {
                self.toast(ToastKind::Error, format!("无法加载键位方案：{error}"), cx);
                return;
            }
        };
        self.keymap = map;
        self.config.keymap_source = source.to_owned();
        self.config.keymap_name = name.to_owned();
        if source == KEYMAP_FF14_ID {
            self.config.pitch_min = 48;
            self.config.pitch_max = 84;
        } else if source == KEYMAP_YYS_ID {
            self.config.pitch_min = 48;
            self.config.pitch_max = 83;
        }
        self.engine.set_keymap(self.keymap.clone());
        self.engine.set_options(self.config.options());
        self.sync_binding_input(window, cx);
        self.save_config_quiet(cx);
        self.toast(ToastKind::Success, format!("已切换到「{name}」"), cx);
        cx.notify();
    }

    fn delete_custom_keymap(
        &mut self,
        source: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = keymap_source_path(&self.config_store, source);
        if path.exists() {
            let _ = std::fs::remove_file(path);
        }
        self.custom_keymaps = discover_custom_keymaps(&self.config_store);
        let name = builtin_name(KEYMAP_FF14_ID);
        self.select_keymap(KEYMAP_FF14_ID, name, window, cx);
    }

    // ───────────────────────── 键位编辑 ─────────────────────────

    fn sync_binding_input(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mapping = self.keymap.mapping(self.edit_pitch);
        let value = mapping.key_string();
        self.binding_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
        });
    }

    fn select_edit_pitch(&mut self, pitch: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_pitch = pitch.min(127);
        self.sync_binding_input(window, cx);
        cx.notify();
    }

    fn step_edit_pitch(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let pitch = (self.edit_pitch as i32 + delta).clamp(0, 127) as u8;
        self.select_edit_pitch(pitch, window, cx);
    }

    fn ensure_writable_keymap(&mut self) -> Result<PathBuf, String> {
        if builtin_keymap(&self.config.keymap_source).is_some() {
            std::fs::create_dir_all(&self.config_store.keymaps_dir)
                .map_err(|error| format!("无法创建键位目录：{error}"))?;
            let base = format!("{} 自定义", builtin_name(&self.config.keymap_source));
            let base = sanitize_filename(&base);
            let mut filename = format!("{base}.txt");
            let mut counter = 2usize;
            while self.config_store.keymaps_dir.join(&filename).exists() {
                filename = format!("{base} ({counter}).txt");
                counter += 1;
            }
            let path = self.config_store.keymaps_dir.join(&filename);
            self.keymap
                .save(&path)
                .map_err(|error| format!("无法创建自定义键位：{error}"))?;
            let name = filename.trim_end_matches(".txt").to_owned();
            self.config.keymap_source = format!("keymaps/{filename}");
            self.config.keymap_name = name;
            self.custom_keymaps = discover_custom_keymaps(&self.config_store);
        }
        let path = keymap_source_path(&self.config_store, &self.config.keymap_source);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        Ok(path)
    }

    fn apply_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.binding_input.read(cx).value().to_string();
        let Some(mapping) = parse_key_string(&raw) else {
            self.toast(
                ToastKind::Error,
                format!("无法识别按键「{}」，请输入如 q、q+、c-、LMB*", raw.trim()),
                cx,
            );
            return;
        };
        let path = match self.ensure_writable_keymap() {
            Ok(path) => path,
            Err(error) => {
                self.toast(ToastKind::Error, error, cx);
                return;
            }
        };
        self.keymap.insert(self.edit_pitch, mapping);
        if let Err(error) = self.keymap.save(&path) {
            self.toast(ToastKind::Error, format!("保存键位失败：{error}"), cx);
            return;
        }
        self.engine.set_keymap(self.keymap.clone());
        self.sync_binding_input(window, cx);
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Success,
            format!(
                "{} 已绑定到 {}",
                crate::core::keymap::note_name(self.edit_pitch),
                mapping.key_string()
            ),
            cx,
        );
        cx.notify();
    }

    fn clear_binding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = match self.ensure_writable_keymap() {
            Ok(path) => path,
            Err(error) => {
                self.toast(ToastKind::Error, error, cx);
                return;
            }
        };
        self.keymap.remove(self.edit_pitch);
        if let Err(error) = self.keymap.save(&path) {
            self.toast(ToastKind::Error, format!("保存键位失败：{error}"), cx);
            return;
        }
        self.engine.set_keymap(self.keymap.clone());
        self.sync_binding_input(window, cx);
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Info,
            format!("已清除 {} 的键位", crate::core::keymap::note_name(self.edit_pitch)),
            cx,
        );
        cx.notify();
    }

    fn adapt_pitch_range(&mut self, cx: &mut Context<Self>) {
        let pitches: Vec<u8> = self.keymap.mappings().keys().copied().collect();
        if let (Some(min), Some(max)) = (pitches.first(), pitches.last()) {
            self.config.pitch_min = *min;
            self.config.pitch_max = *max;
            self.engine.set_options(self.config.options());
            self.save_config_quiet(cx);
            self.toast(ToastKind::Info, format!("目标音域已适配为 {min}–{max}"), cx);
        }
    }

    // ───────────────────────── 通道 ─────────────────────────

    fn set_channel_enabled(&mut self, index: usize, enabled: bool, cx: &mut Context<Self>) {
        if let Some(channel) = self.config.channels.get_mut(index) {
            channel.enabled = enabled;
            self.apply_channels(cx);
        }
    }

    fn set_channel_auto(&mut self, index: usize, auto: bool, cx: &mut Context<Self>) {
        if let Some(channel) = self.config.channels.get_mut(index) {
            channel.auto_transpose = auto;
            self.apply_channels(cx);
        }
    }

    fn step_channel_transpose(&mut self, index: usize, delta: i32, cx: &mut Context<Self>) {
        if let Some(channel) = self.config.channels.get_mut(index) {
            channel.transpose = (channel.transpose + delta).clamp(-24, 24);
            self.apply_channels(cx);
        }
    }

    fn open_picker(&mut self, kind: PickerKind, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = Some(PickerState {
            kind,
            query: String::new(),
        });
        self.picker_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        let handle = self.picker_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn close_picker(&mut self, cx: &mut Context<Self>) {
        self.picker = None;
        cx.notify();
    }

    fn choose_window(
        &mut self,
        channel_index: usize,
        choice: Option<&WindowInfo>,
        cx: &mut Context<Self>,
    ) {
        if let Some(channel) = self.config.channels.get_mut(channel_index) {
            channel.window = choice.map(WindowInfo::to_target);
            self.apply_channels(cx);
            self.toast(
                ToastKind::Info,
                choice.map_or_else(
                    || format!("通道 {} 将发送到前台窗口（SendInput）", channel_index + 1),
                    |window| format!("通道 {} 已指向：{}", channel_index + 1, window.title),
                ),
                cx,
            );
        }
        self.close_picker(cx);
    }

    fn choose_track(&mut self, channel_index: usize, track: Option<usize>, cx: &mut Context<Self>) {
        if let Some(channel) = self.config.channels.get_mut(channel_index) {
            channel.track = track;
            self.apply_channels(cx);
            self.toast(
                ToastKind::Info,
                match track {
                    Some(index) => format!("通道 {} 已选择音轨 {}", channel_index + 1, index + 1),
                    None => format!("通道 {} 将播放全部非打击乐音轨", channel_index + 1),
                },
                cx,
            );
        }
        self.close_picker(cx);
    }

    // ───────────────────────── 播放列表 ─────────────────────────

    fn open_new_playlist_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = unique_playlist_name(&self.config.playlists, "新列表");
        self.dialog = Some(DialogState {
            kind: DialogKind::NewPlaylist,
            title: "新建播放列表".into(),
            message: "给新的播放列表取一个名字".into(),
            confirm_label: "创建".into(),
            danger: false,
        });
        self.dialog_input.update(cx, |state, cx| {
            state.set_value(name, window, cx);
        });
        let handle = self.dialog_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn open_rename_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self.config.current_playlist;
        let Some(playlist) = self.config.playlists.get(index) else {
            return;
        };
        let name = playlist.name.clone();
        self.dialog = Some(DialogState {
            kind: DialogKind::RenamePlaylist(index),
            title: "重命名播放列表".into(),
            message: "输入一个新的名称".into(),
            confirm_label: "保存".into(),
            danger: false,
        });
        self.dialog_input.update(cx, |state, cx| {
            state.set_value(name, window, cx);
        });
        let handle = self.dialog_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn open_rename_ai_midi_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let midi_name = match &self.ai_transcription {
            AiTranscriptionState::Ready { midi_name, .. } => midi_name.clone(),
            _ => return,
        };
        let stem = Path::new(&midi_name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(&midi_name)
            .to_string();
        self.dialog = Some(DialogState {
            kind: DialogKind::RenameAiMidi,
            title: "重命名 MIDI 文件".into(),
            message: "输入新的文件名（不需要输入 .mid 扩展名）。文件将保存在原来的 midishow 文件夹中。".into(),
            confirm_label: "保存".into(),
            danger: false,
        });
        self.dialog_input.update(cx, |state, cx| {
            state.set_value(stem, window, cx);
        });
        let handle = self.dialog_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn open_rename_track_dialog(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self
            .config
            .current_playlist()
            .and_then(|playlist| playlist.files.get(index))
            .cloned()
        else {
            self.toast(ToastKind::Warning, "找不到要重命名的曲目", cx);
            return;
        };
        let old_name = Path::new(&path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&path);
        let stem = Path::new(old_name)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or(old_name)
            .to_string();
        self.dialog = Some(DialogState {
            kind: DialogKind::RenameTrack(index),
            title: "重命名曲目文件".into(),
            message: "输入新的文件名（不需要输入扩展名）。将同时重命名磁盘文件并更新所有播放列表中的路径。".into(),
            confirm_label: "保存".into(),
            danger: false,
        });
        self.dialog_input.update(cx, |state, cx| {
            state.set_value(stem, window, cx);
        });
        let handle = self.dialog_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn rename_track_file(
        &mut self,
        index: usize,
        input: &str,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, String> {
        let Some(old_path) = self
            .config
            .current_playlist()
            .and_then(|playlist| playlist.files.get(index))
            .cloned()
        else {
            return Err("找不到要重命名的曲目".to_string());
        };
        self.rename_midi_file_by_path(&old_path, input, cx)
    }

    fn rename_ai_midi_file(
        &mut self,
        input: &str,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, String> {
        let Some(old_path) = (match &self.ai_transcription {
            AiTranscriptionState::Ready {
                midi_path,
                ..
            } => Some(midi_path.clone()),
            _ => None,
        }) else {
            return Err("当前没有可重命名的 MIDI 文件".to_string());
        };
        self.rename_midi_file_by_path(&old_path, input, cx)
    }

    fn rename_midi_file_by_path(
        &mut self,
        old_path: &str,
        input: &str,
        cx: &mut Context<Self>,
    ) -> Result<Option<String>, String> {
        let old_path_buf = PathBuf::from(old_path);
        let old_name = old_path_buf
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "找不到要重命名的 MIDI 文件".to_string())?
            .to_string();
        let stem = normalize_ai_midi_stem(input)?;
        let extension = Path::new(&old_name)
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("mid");
        let new_name = format!("{stem}.{extension}");
        if new_name.eq_ignore_ascii_case(&old_name) {
            return Ok(None);
        }
        let parent = old_path_buf
            .parent()
            .ok_or_else(|| "找不到 MIDI 文件所在的文件夹".to_string())?;
        let new_path_buf = parent.join(&new_name);
        let new_path = new_path_buf.to_string_lossy().into_owned();
        let playlist_conflict = self
            .config
            .playlists
            .iter()
            .any(|playlist| playlist.files.iter().any(|file| file == &new_path));
        if new_path_buf.exists()
            || self.midi_cache.contains_key(&new_path)
            || playlist_conflict
        {
            return Err(format!("目标文件夹中已存在同名文件：{new_name}"));
        }
        let cached_midi = self.midi_cache.get(old_path).cloned();
        std::fs::rename(&old_path_buf, &new_path_buf)
            .map_err(|error| format!("无法重命名 MIDI 文件：{error}"))?;

        let mut playlist_changed = false;
        for playlist in &mut self.config.playlists {
            for file in &mut playlist.files {
                if file == old_path {
                    *file = new_path.clone();
                    playlist_changed = true;
                }
            }
        }
        let mut ai_marker_changed = false;
        for marked in &mut self.config.ai_generated_files {
            if marked == old_path {
                *marked = new_path.clone();
                ai_marker_changed = true;
            }
        }
        let was_loaded = self.loaded_path.as_deref() == Some(old_path);
        if was_loaded {
            self.loaded_path = Some(new_path.clone());
            if let Some(midi) = self.midi.as_ref() {
                let mut renamed = (**midi).clone();
                renamed.name = new_name.clone();
                renamed.path = Some(new_path_buf);
                self.midi = Some(Arc::new(renamed));
            }
        }
        if self.config.last_file.as_deref() == Some(old_path) {
            self.config.last_file = Some(new_path.clone());
            playlist_changed = true;
        }
        if let Some(cached) = cached_midi {
            self.midi_cache.remove(old_path);
            self.midi_cache.insert(new_path.clone(), cached);
        }
        if let Some(editor) = self.ai_edit.as_mut() {
            if editor.midi_path == old_path {
                editor.midi_path = new_path.clone();
            }
        }
        match &mut self.ai_transcription {
            AiTranscriptionState::Ready {
                midi_name,
                midi_path,
                ..
            }
            | AiTranscriptionState::Adjusting {
                midi_name,
                midi_path,
                ..
            } if midi_path == old_path => {
                *midi_name = new_name.clone();
                *midi_path = new_path;
            }
            _ => {}
        }
        if playlist_changed || ai_marker_changed {
            self.save_config_quiet(cx);
        }
        Ok(Some(new_name))
    }

    fn open_confirm_dialog(&mut self, kind: DialogKind, cx: &mut Context<Self>) {
        let (title, message, confirm_label, danger) = match kind {
            DialogKind::ClearPlaylist => (
                "清空播放列表",
                "将移除此列表中的所有曲目，但不会删除磁盘上的 MIDI 文件。",
                "清空列表",
                true,
            ),
            DialogKind::DeletePlaylist(_) if self.config.playlists.len() <= 1 => {
                (
                    "删除播放列表",
                    "这是最后一个播放列表。确认后将清空其中的曲目并重置名称为「默认列表」；磁盘上的 MIDI 文件不会被删除。",
                    "删除并重置",
                    true,
                )
            }
            DialogKind::DeletePlaylist(_) => {
                (
                    "删除播放列表",
                    "确认删除这个播放列表吗？其中的曲目文件不会被删除。",
                    "删除列表",
                    true,
                )
            }
            _ => return,
        };
        self.dialog = Some(DialogState {
            kind,
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            danger,
        });
        cx.notify();
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    fn confirm_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        match dialog.kind {
            DialogKind::NewPlaylist => {
                let name = self.dialog_input.read(cx).value().trim().to_string();
                let name = if name.is_empty() {
                    "新列表".to_string()
                } else {
                    name
                };
                let name = unique_playlist_name(&self.config.playlists, &name);
                self.config.playlists.push(Playlist {
                    name: name.clone(),
                    files: Vec::new(),
                });
                self.config.current_playlist = self.config.playlists.len() - 1;
                self.search_query.clear();
                self.search_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                self.save_config_quiet(cx);
                self.toast(ToastKind::Success, format!("已创建播放列表「{name}」"), cx);
            }
            DialogKind::RenamePlaylist(index) => {
                let name = self.dialog_input.read(cx).value().trim().to_string();
                if name.is_empty() {
                    self.dialog = Some(dialog);
                    self.toast(ToastKind::Warning, "播放列表名称不能为空", cx);
                    return;
                }
                if self
                    .config
                    .playlists
                    .iter()
                    .enumerate()
                    .any(|(i, playlist)| i != index && playlist.name == name)
                {
                    self.dialog = Some(dialog);
                    self.toast(ToastKind::Warning, "已存在同名播放列表", cx);
                    return;
                }
                if let Some(playlist) = self.config.playlists.get_mut(index) {
                    playlist.name = name.clone();
                }
                self.save_config_quiet(cx);
                self.toast(ToastKind::Success, format!("已重命名为「{name}」"), cx);
            }
            DialogKind::RenameAiMidi => {
                let name = self.dialog_input.read(cx).value().trim().to_string();
                match self.rename_ai_midi_file(&name, cx) {
                    Ok(Some(new_name)) => {
                        self.toast(
                            ToastKind::Success,
                            format!("已重命名 MIDI 文件为「{new_name}」"),
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(message) => {
                        self.dialog = Some(dialog);
                        self.toast(ToastKind::Warning, message, cx);
                        return;
                    }
                }
            }
            DialogKind::RenameTrack(index) => {
                let name = self.dialog_input.read(cx).value().trim().to_string();
                match self.rename_track_file(index, &name, cx) {
                    Ok(Some(new_name)) => {
                        self.toast(
                            ToastKind::Success,
                            format!("已重命名曲目文件为「{new_name}」"),
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(message) => {
                        self.dialog = Some(dialog);
                        self.toast(ToastKind::Warning, message, cx);
                        return;
                    }
                }
            }
            DialogKind::ClearPlaylist => {
                let had_loaded = self.loaded_path.as_ref().is_some_and(|loaded| {
                    self.config
                        .current_playlist()
                        .is_some_and(|playlist| playlist.files.iter().any(|file| file == loaded))
                });
                if let Some(playlist) = self.config.current_playlist_mut() {
                    playlist.files.clear();
                }
                self.selected_track = None;
                self.search_query.clear();
                self.search_input.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                });
                if had_loaded {
                    self.unload_current(cx);
                } else {
                    self.save_config_quiet(cx);
                }
                self.toast(ToastKind::Info, "播放列表已清空（文件仍保留在磁盘上）", cx);
            }
            DialogKind::DeletePlaylist(index) => {
                if index >= self.config.playlists.len() {
                    return;
                }
                if self.config.playlists.len() <= 1 {
                    if let Some(playlist) = self.config.playlists.get_mut(index) {
                        playlist.name = "默认列表".to_string();
                        playlist.files.clear();
                    }
                    self.config.current_playlist = index;
                    self.search_query.clear();
                    self.search_input.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                    });
                    self.unload_current(cx);
                    self.save_config_quiet(cx);
                    self.toast(ToastKind::Info, "播放列表已重置为「默认列表」", cx);
                } else {
                    let deleted = self.config.playlists.remove(index);
                    if self.config.current_playlist >= self.config.playlists.len() {
                        self.config.current_playlist = self.config.playlists.len() - 1;
                    } else if self.config.current_playlist > index {
                        self.config.current_playlist -= 1;
                    }
                    self.selected_track = self.current_loaded_position();
                    if self
                        .loaded_path
                        .as_ref()
                        .is_some_and(|loaded| deleted.files.iter().any(|file| file == loaded))
                        && self.snapshot.status != EngineStatus::Idle
                    {
                        self.engine.stop();
                        self.snapshot = self.engine.snapshot();
                    }
                    self.search_query.clear();
                    self.search_input.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                    });
                    self.save_config_quiet(cx);
                    self.toast(
                        ToastKind::Info,
                        format!("已删除播放列表「{}」", deleted.name),
                        cx,
                    );
                }
            }
        }
        cx.notify();
    }

    fn switch_playlist(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.config.playlists.len() {
            return;
        }
        self.config.current_playlist = index;
        self.selected_track = self.current_loaded_position();
        self.search_query.clear();
        self.search_input.update(cx, |state, cx| {
            state.set_value("", window, cx);
        });
        self.save_config_quiet(cx);
        cx.notify();
    }

    fn click_track_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let path = self
            .config
            .current_playlist()
            .and_then(|playlist| playlist.files.get(index))
            .cloned();
        if let Some(path) = path {
            self.selected_track = Some(index);
            if self.loaded_path.as_deref() != Some(path.as_str()) {
                self.load_track(path, false, cx);
            } else {
                cx.notify();
            }
        }
    }

    fn play_track_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let path = self
            .config
            .current_playlist()
            .and_then(|playlist| playlist.files.get(index))
            .cloned();
        if let Some(path) = path {
            if self.loaded_path.as_deref() == Some(path.as_str())
                && self.snapshot.status == EngineStatus::Playing
            {
                self.engine.pause();
                self.snapshot = self.engine.snapshot();
                cx.notify();
                return;
            }
            self.selected_track = Some(index);
            if self.load_track(path.clone(), false, cx) {
                self.engine.play();
                self.snapshot = self.engine.snapshot();
                self.toast(ToastKind::Info, format!("正在播放 · {}", file_stem(&path)), cx);
            }
        }
    }

    fn restart_track_row(&mut self, index: usize, cx: &mut Context<Self>) {
        let path = self
            .config
            .current_playlist()
            .and_then(|playlist| playlist.files.get(index))
            .cloned();
        if let Some(path) = path {
            self.selected_track = Some(index);
            if self.load_track(path.clone(), false, cx) {
                self.engine.play_from_start();
                self.snapshot = self.engine.snapshot();
                self.toast(
                    ToastKind::Info,
                    format!("从头播放 · {}", file_stem(&path)),
                    cx,
                );
            }
        }
    }

    fn remove_track(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.selected_track.is_some_and(|selected| selected > index) {
            self.selected_track = self.selected_track.map(|selected| selected - 1);
        } else if self.selected_track == Some(index) {
            self.selected_track = None;
        }
        let removed = {
            let Some(playlist) = self.config.playlists.get_mut(self.config.current_playlist) else {
                return;
            };
            if index >= playlist.files.len() {
                return;
            }
            playlist.files.remove(index)
        };
        let was_loaded = self.loaded_path.as_deref() == Some(removed.as_str());
        if was_loaded {
            self.loaded_path = None;
            self.selected_track = None;
            let next = self
                .config
                .current_playlist()
                .and_then(|playlist| {
                    if playlist.files.is_empty() {
                        None
                    } else {
                        Some(playlist.files[index.min(playlist.files.len() - 1)].clone())
                    }
                });
            self.midi = None;
            self.sync_channels_for_midi();
            self.engine.unload();
            self.snapshot = self.engine.snapshot();
            self.last_completion_seq = self.snapshot.completion_seq;
            self.ab_a = None;
            self.ab_b = None;
            self.config.last_file = None;
            if let Some(next) = next.filter(|path| self.track_available(path)) {
                self.load_track(next, false, cx);
            }
        }
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Info,
            format!("已从列表移除「{}」", file_stem(&removed)),
            cx,
        );
        cx.notify();
    }

    fn reorder_track(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let changed = self
            .config
            .playlists
            .get_mut(self.config.current_playlist)
            .is_some_and(|playlist| playlist.reorder(from, to));
        if changed {
            self.selected_track = self.current_loaded_position();
            self.save_config_quiet(cx);
            self.toast(ToastKind::Info, "曲目顺序已更新", cx);
        }
    }

    fn remove_selected_track(&mut self, cx: &mut Context<Self>) {
        match self.selected_track {
            Some(index) => self.remove_track(index, cx),
            None => self.toast(ToastKind::Info, "请先在列表中选中一首曲目", cx),
        }
    }

    fn choose_playlist_from_picker(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker = None;
        self.switch_playlist(index, window, cx);
    }

    fn choose_keymap_from_picker(
        &mut self,
        source: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picker = None;
        self.select_keymap(source, name, window, cx);
    }

    fn reset_keymap_default(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = builtin_name(KEYMAP_FF14_ID);
        self.select_keymap(KEYMAP_FF14_ID, name, window, cx);
    }

    // ───────────────────────── 速度、定时、时间 ─────────────────────────

    fn step_speed(&mut self, delta: f64, cx: &mut Context<Self>) {
        let next = (((self.config.speed + delta) * 10.0).round() / 10.0).clamp(0.1, 100.0);
        if (next - self.config.speed).abs() > 1e-9 {
            self.config.speed = next;
            self.engine.set_speed(next);
            self.save_config_quiet(cx);
            cx.notify();
        }
    }

    fn set_speed_preset(&mut self, speed: f64, cx: &mut Context<Self>) {
        if (self.config.speed - speed).abs() <= 1e-9 {
            return;
        }
        self.config.speed = speed;
        self.engine.set_speed(speed);
        self.save_config_quiet(cx);
        self.toast(ToastKind::Info, format!("播放倍速 · {:.1}×", speed), cx);
        cx.notify();
    }

    fn reset_speed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.config.speed = 1.0;
        self.engine.set_speed(1.0);
        self.speed_slider.update(cx, |state, cx| {
            state.set_value(1.0_f32, window, cx);
        });
        self.save_config_quiet(cx);
        self.toast(ToastKind::Info, "播放速度已重置为 1.00×", cx);
    }

    fn cycle_play_mode(&mut self, cx: &mut Context<Self>) {
        self.config.play_mode = self.config.play_mode.next();
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Info,
            format!("播放模式 · {}", self.config.play_mode.label()),
            cx,
        );
    }

    fn set_play_mode(&mut self, mode: PlayMode, cx: &mut Context<Self>) {
        if self.config.play_mode != mode {
            self.config.play_mode = mode;
            self.save_config_quiet(cx);
            self.toast(
                ToastKind::Info,
                format!("默认播放模式 · {}", mode.label()),
                cx,
            );
            cx.notify();
        }
    }

    fn toggle_decompose(&mut self, value: bool, cx: &mut Context<Self>) {
        self.config.decompose = value;
        self.apply_options(cx);
        self.toast(
            ToastKind::Info,
            if value {
                "已开启和弦分解：同窗音符将按音高依次弹出"
            } else {
                "已切回普通模式：和弦同时按下"
            },
            cx,
        );
    }

    fn adjust_pitch_min(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.config.pitch_min as i32 + delta).clamp(0, self.config.pitch_max as i32);
        if next as u8 != self.config.pitch_min {
            self.config.pitch_min = next as u8;
            self.apply_options(cx);
        }
    }

    fn adjust_pitch_max(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.config.pitch_max as i32 + delta).clamp(self.config.pitch_min as i32, 127);
        if next as u8 != self.config.pitch_max {
            self.config.pitch_max = next as u8;
            self.apply_options(cx);
        }
    }

    fn sync_ntp(&mut self, cx: &mut Context<Self>) {
        NtpClock::global().sync_in_background();
        self.ntp = NtpClock::global().snapshot();
        self.toast(ToastKind::Info, "正在与 NTP 服务器同步时间…", cx);
    }

    fn adjust_latency(&mut self, delta: i64, window: &mut Window, cx: &mut Context<Self>) {
        let next = (self.config.latency_comp_ms as i64 + delta).clamp(0, 60_000) as u64;
        if next != self.config.latency_comp_ms {
            self.config.latency_comp_ms = next;
            self.latency_input.update(cx, |state, cx| {
                state.set_value(next.to_string(), window, cx);
            });
            self.save_config_quiet(cx);
            cx.notify();
        }
    }

    fn schedule_from_input(&mut self, cx: &mut Context<Self>) {
        if self.midi.is_none() {
            self.toast(ToastKind::Warning, "请先加载一首曲目，再设置定时播放", cx);
            return;
        }
        let raw = self.schedule_input.read(cx).value().to_string();
        let (target_ms, display) = match parse_schedule_input(&raw) {
            Ok(value) => value,
            Err(error) => {
                self.toast(ToastKind::Error, error, cx);
                return;
            }
        };
        let effective = target_ms - self.config.latency_comp_ms as f64;
        // 定时任务始终从曲首完整播放。
        self.ab_a = None;
        self.ab_b = None;
        self.engine.set_loop_points(None, None);
        if self.engine.schedule_play(effective) {
            self.schedule_original_target_ms = Some(target_ms);
            self.snapshot = self.engine.snapshot();
            let ntp_hint = if NtpClock::global().is_synced() {
                "NTP 校准时钟"
            } else {
                "系统时钟（NTP 尚未同步）"
            };
            self.toast(
                if NtpClock::global().is_synced() {
                    ToastKind::Success
                } else {
                    ToastKind::Warning
                },
                format!(
                    "定时播放已设定：{display}（{ntp_hint}，提前 {} ms 触发）",
                    self.config.latency_comp_ms
                ),
                cx,
            );
        }
        cx.notify();
    }

    fn cancel_schedule(&mut self, cx: &mut Context<Self>) {
        self.engine.cancel_schedule();
        self.schedule_original_target_ms = None;
        self.snapshot = self.engine.snapshot();
        self.toast(ToastKind::Info, "定时播放已取消", cx);
    }

    fn restart_as_admin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if platform::relaunch_as_admin() {
            self.toast(ToastKind::Info, "已请求管理员权限，正在重启…", cx);
            window.remove_window();
        } else {
            self.toast(ToastKind::Error, "无法请求管理员权限，请手动以管理员身份运行", cx);
        }
    }

    fn open_config_folder(&mut self, cx: &mut Context<Self>) {
        let dir = self
            .config_store
            .path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let result = std::process::Command::new("explorer.exe").arg(&dir).spawn();
        if let Err(error) = result {
            self.toast(ToastKind::Error, format!("无法打开配置目录：{error}"), cx);
        }
    }

    fn reset_settings_to_defaults(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let defaults = AppConfig::default();
        self.config.play_mode = defaults.play_mode;
        self.config.decompose = defaults.decompose;
        self.config.speed = defaults.speed;
        self.config.latency_comp_ms = defaults.latency_comp_ms;
        self.config.pitch_min = defaults.pitch_min;
        self.config.pitch_max = defaults.pitch_max;
        self.config.ai_device = defaults.ai_device;
        self.config.ai_model = defaults.ai_model;
        self.config.ai_keep_backend_in_memory = defaults.ai_keep_backend_in_memory;
        #[cfg(not(target_family = "wasm"))]
        ai_native::set_keep_backend_resident(self.config.ai_keep_backend_in_memory);
        self.engine.set_options(self.config.options());
        self.engine.set_speed(self.config.speed);
        let speed = self.config.speed;
        self.speed_slider.update(cx, |state, cx| {
            state.set_value(speed as f32, window, cx);
        });
        self.speed_input.update(cx, |state, cx| {
            state.set_value(format!("{speed:.1}"), window, cx);
        });
        let latency = self.config.latency_comp_ms.to_string();
        self.latency_input.update(cx, |state, cx| {
            state.set_value(latency, window, cx);
        });
        self.save_config_quiet(cx);
        self.toast(
            ToastKind::Info,
            "已恢复默认设置；播放列表、键位映射和窗口尺寸保持不变",
            cx,
        );
        cx.notify();
    }

    // ───────────────────────── 钢琴卷帘 / AB 循环 ─────────────────────────

    fn pointer_time(&self, position: Point<Pixels>) -> Option<f64> {
        let bounds = self.roll_bounds?;
        let midi = self.midi.as_ref()?;
        let width = bounds.size.width.as_f32();
        if width <= 1.0 || midi.length <= 0.0 {
            return None;
        }
        let x = position.x.as_f32() - bounds.origin.x.as_f32();
        let fraction = (x / width).clamp(0.0, 1.0);
        Some(fraction as f64 * midi.length)
    }

    fn ab_pixel_distance(&self, point: AbPoint, position: Point<Pixels>) -> Option<f32> {
        let bounds = self.roll_bounds?;
        let duration = self.midi.as_ref()?.length.max(0.0001);
        let time = match point {
            AbPoint::A => self.ab_a?,
            AbPoint::B => self.ab_b?,
        };
        let width = bounds.size.width.as_f32();
        let marker_x = bounds.origin.x.as_f32() + (time / duration) as f32 * width;
        Some((position.x.as_f32() - marker_x).abs())
    }

    fn on_roll_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(time) = self.pointer_time(event.position) else {
            return;
        };
        if event.button == MouseButton::Left {
            self.scrubbing = true;
            self.scrub_resume = self.engine.snapshot().status == EngineStatus::Idle;
            self.engine.seek(time);
            self.snapshot = self.engine.snapshot();
            cx.notify();
        } else if event.button == MouseButton::Right {
            match (self.ab_a, self.ab_b) {
                (None, _) => {
                    self.ab_a = Some(time);
                    self.ab_b = None;
                    self.ab_drag = None;
                    self.engine.set_loop_points(None, None);
                    self.toast(
                        ToastKind::Info,
                        format!("A 点：{} · 再次右键设置 B 点", format_time(time)),
                        cx,
                    );
                }
                (Some(a), None) => {
                    let (a, b) = if time >= a { (a, time) } else { (time, a) };
                    if b - a < 0.02 {
                        self.toast(ToastKind::Warning, "AB 区间太短，请选择更远的位置", cx);
                        return;
                    }
                    self.ab_a = Some(a);
                    self.ab_b = Some(b);
                    self.engine.set_loop_points(Some(a), Some(b));
                    self.engine.seek(a);
                    if self.engine.snapshot().status == EngineStatus::Idle {
                        self.engine.play();
                    }
                    self.snapshot = self.engine.snapshot();
                    self.toast(
                        ToastKind::Success,
                        format!("AB 循环已开启：{} → {}", format_time(a), format_time(b)),
                        cx,
                    );
                }
                (Some(_), Some(_)) => {
                    let near_a = self.ab_pixel_distance(AbPoint::A, event.position).unwrap_or(999.0) <= 10.0;
                    let near_b = self.ab_pixel_distance(AbPoint::B, event.position).unwrap_or(999.0) <= 10.0;
                    if near_a {
                        self.ab_drag = Some(AbPoint::A);
                        cx.notify();
                    } else if near_b {
                        self.ab_drag = Some(AbPoint::B);
                        cx.notify();
                    } else {
                        self.ab_a = None;
                        self.ab_b = None;
                        self.ab_drag = None;
                        self.engine.set_loop_points(None, None);
                        self.toast(ToastKind::Info, "已清除 AB 循环点", cx);
                    }
                }
            }
        }
    }

    fn on_roll_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.scrubbing && event.pressed_button == Some(MouseButton::Left) {
            if let Some(time) = self.pointer_time(event.position) {
                self.engine.seek(time);
                self.snapshot = self.engine.snapshot();
                cx.notify();
            }
        } else if let Some(point) = self.ab_drag {
            if event.pressed_button == Some(MouseButton::Right) {
                if let Some(time) = self.pointer_time(event.position) {
                    let duration = self.midi.as_ref().map(|midi| midi.length).unwrap_or(0.0);
                    let gap = 0.05f64.min(duration / 2.0);
                    match (point, self.ab_a, self.ab_b) {
                        (AbPoint::A, Some(_), Some(b)) => {
                            let a = time.clamp(0.0, (b - gap).max(0.0));
                            self.ab_a = Some(a);
                            self.engine.set_loop_points(Some(a), Some(b));
                        }
                        (AbPoint::B, Some(a), Some(_)) => {
                            let b = time.clamp((a + gap).min(duration), duration);
                            self.ab_b = Some(b);
                            self.engine.set_loop_points(Some(a), Some(b));
                        }
                        _ => {}
                    }
                    cx.notify();
                }
            }
        }
    }

    fn on_roll_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button == MouseButton::Left && self.scrubbing {
            self.scrubbing = false;
            if self.scrub_resume && self.midi.is_some() {
                self.engine.play();
            }
            self.snapshot = self.engine.snapshot();
            cx.notify();
        } else if event.button == MouseButton::Right && self.ab_drag.is_some() {
            self.ab_drag = None;
            self.toast(
                ToastKind::Info,
                match (self.ab_a, self.ab_b) {
                    (Some(a), Some(b)) => format!("AB 循环区域已调整：{} → {}", format_time(a), format_time(b)),
                    _ => "AB 标记已调整".into(),
                },
                cx,
            );
        }
    }
}

impl Drop for AppView {
    fn drop(&mut self) {
        self.hotkey.stop();
        self.engine.shutdown();
    }
}

// ───────────────────────── 纯逻辑辅助函数 ─────────────────────────

fn load_configured_keymap(
    store: &ConfigStore,
    config: &AppConfig,
) -> (KeyMap, String, String, Option<String>) {
    let source = config.keymap_source.clone();
    if let Some(map) = builtin_keymap(&source) {
        return (
            map,
            source,
            builtin_name(&config.keymap_source).to_owned(),
            None,
        );
    }
    let path = keymap_source_path(store, &source);
    match KeyMap::load(&path) {
        Ok((map, _)) => (map, source, config.keymap_name.clone(), None),
        Err(error) => (
            KeyMap::ff14(),
            KEYMAP_FF14_ID.to_owned(),
            builtin_name(KEYMAP_FF14_ID).to_owned(),
            Some(format!("键位方案加载失败，已切回 FF14：{error}")),
        ),
    }
}

fn keymap_source_path(store: &ConfigStore, source: &str) -> PathBuf {
    let path = Path::new(source);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        let base = store
            .path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join(path)
    }
}

fn discover_custom_keymaps(store: &ConfigStore) -> Vec<(String, String)> {
    let mut result = Vec::new();
    let Ok(entries) = std::fs::read_dir(&store.keymaps_dir) else {
        return result;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_txt = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"));
        if !is_txt {
            continue;
        }
        let Some(filename) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some(stem) = path.file_stem().and_then(|name| name.to_str()) else {
            continue;
        };
        result.push((stem.to_owned(), format!("keymaps/{filename}")));
    }
    result.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    result
}

fn resolve_channel_windows(channels: &mut [ChannelConfig], windows: &[WindowInfo]) -> bool {
    let mut changed = false;
    for channel in channels {
        let Some(target) = channel.window.as_mut() else {
            continue;
        };
        let found = resolved_window(target, windows);
        match found {
            Some(window) => {
                if target.hwnd != window.hwnd {
                    target.hwnd = window.hwnd;
                    changed = true;
                }
                if target.title != window.title {
                    target.title = window.title;
                    changed = true;
                }
                if target.pid != window.pid {
                    target.pid = window.pid;
                    changed = true;
                }
                if target.process != window.process {
                    target.process = window.process;
                    changed = true;
                }
            }
            None => {
                if target.hwnd != 0 {
                    target.hwnd = 0;
                    changed = true;
                }
            }
        }
    }
    changed
}

fn resolved_window(target: &WindowTarget, windows: &[WindowInfo]) -> Option<WindowInfo> {
    if target.hwnd != 0 {
        if let Some(found) = windows.iter().find(|window| {
            window.hwnd == target.hwnd
                && window.pid == target.pid
                && (window.title == target.title || window.process.eq_ignore_ascii_case(&target.process))
        }) {
            return Some(found.clone());
        }
    }
    platform::resolve_window_target(target, windows)
}

fn navigate_candidates(
    mode: PlayMode,
    count: usize,
    current: Option<usize>,
    direction: i32,
) -> Vec<usize> {
    if count == 0 {
        return Vec::new();
    }
    match mode {
        PlayMode::Random => {
            let mut seen = HashSet::new();
            let mut out = Vec::new();
            let mut avoid = current;
            while out.len() < count {
                let mut index = random_index(count);
                let mut guard = 0;
                while (seen.contains(&index) || (out.is_empty() && count > 1 && Some(index) == avoid))
                    && guard < count * 4
                {
                    index = (index + 1) % count;
                    guard += 1;
                }
                if seen.contains(&index) {
                    if let Some(free) = (0..count).find(|candidate| !seen.contains(candidate)) {
                        index = free;
                    } else {
                        break;
                    }
                }
                seen.insert(index);
                out.push(index);
                avoid = None;
            }
            out
        }
        PlayMode::ListLoop => {
            let mut out = Vec::with_capacity(count);
            let mut cursor = match (current, direction > 0) {
                (Some(c), true) => (c + 1) % count,
                (Some(c), false) => (c + count - 1) % count,
                (None, true) => 0,
                (None, false) => count - 1,
            };
            for _ in 0..count {
                out.push(cursor);
                cursor = if direction > 0 {
                    (cursor + 1) % count
                } else {
                    (cursor + count - 1) % count
                };
            }
            out
        }
        PlayMode::Single | PlayMode::SingleLoop | PlayMode::List => {
            let mut out = Vec::new();
            if direction > 0 {
                let start = current.map(|c| c + 1).unwrap_or(0);
                if start < count {
                    out.extend(start..count);
                }
            } else {
                let start = current.unwrap_or(0);
                let first = if current.is_some() {
                    start.saturating_sub(1)
                } else {
                    0
                };
                for index in (0..=first.min(count - 1)).rev() {
                    out.push(index);
                }
            }
            out
        }
    }
}

fn random_index(bound: usize) -> usize {
    static STATE: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    if bound <= 1 {
        return 0;
    }
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(1);
    let mut x = STATE.load(Ordering::Relaxed) ^ time.rotate_left(17);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    STATE.store(x, Ordering::Relaxed);
    (x % bound as u64) as usize
}

fn unique_playlist_name(playlists: &[Playlist], base: &str) -> String {
    if !playlists.iter().any(|playlist| playlist.name == base) {
        return base.to_owned();
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base} ({counter})");
        if !playlists.iter().any(|playlist| playlist.name == candidate) {
            return candidate;
        }
        counter += 1;
    }
}

fn sanitize_filename(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    if trimmed.is_empty() {
        "keymap".into()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn file_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or(path)
        .to_owned()
}

fn short_error(error: &anyhow::Error) -> String {
    let text = format!("{error:#}");
    text.lines().next().unwrap_or("未知错误").chars().take(160).collect()
}

fn default_schedule_time() -> String {
    let now = Local::now() + chrono::Duration::minutes(3);
    now.format("%H:%M:%S").to_string()
}

fn parse_local_datetime(date: NaiveDate, time: NaiveTime) -> Result<chrono::DateTime<Local>, String> {
    match Local.from_local_datetime(&date.and_time(time)) {
        LocalResult::Single(value) => Ok(value),
        LocalResult::Ambiguous(value, _) => Ok(value),
        LocalResult::None => Err("该本地时间不存在（夏令时切换），请换一个时间".into()),
    }
}

fn parse_schedule_input(input: &str) -> Result<(f64, String), String> {
    let parts: Vec<&str> = input.trim().split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return Err("时间格式应为 HH:MM:SS，例如 20:30:00".into());
    }
    let parsed: Result<Vec<u32>, _> = parts.iter().map(|part| part.trim().parse::<u32>()).collect();
    let parsed = parsed.map_err(|_| "时间只能包含数字和冒号".to_string())?;
    let (hour, minute, second) = if parsed.len() == 3 {
        (parsed[0], parsed[1], parsed[2])
    } else {
        (0, parsed[0], parsed[1])
    };
    if hour >= 24 || minute >= 60 || second >= 60 {
        return Err("时间超出范围：小时 0–23，分钟与秒 0–59".into());
    }
    let time = NaiveTime::from_hms_opt(hour, minute, second)
        .ok_or_else(|| "无效时间".to_string())?;
    let now_ms = NtpClock::global().now_unix_ms();
    let now_local = Local
        .timestamp_millis_opt(now_ms.round() as i64)
        .single()
        .unwrap_or_else(Local::now);
    let mut date = now_local.date_naive();
    let mut target = parse_local_datetime(date, time)?;
    if target.timestamp_millis() as f64 <= now_ms {
        date = date.succ_opt().ok_or_else(|| "日期超出范围".to_string())?;
        target = parse_local_datetime(date, time)?;
    }
    Ok((
        target.timestamp_millis() as f64,
        target.format("%m月%d日 %H:%M:%S").to_string(),
    ))
}

pub fn format_local_time(unix_ms: f64, format: &str) -> String {
    Local
        .timestamp_millis_opt(unix_ms.round() as i64)
        .single()
        .map(|datetime| datetime.format(format).to_string())
        .unwrap_or_else(|| "--:--".into())
}

pub fn format_duration_ms(ms: f64) -> String {
    let total_seconds = (ms.max(0.0) / 1000.0).ceil() as u64;
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Playlist, navigate_candidates, normalize_ai_midi_stem, parse_schedule_input,
        unique_playlist_name,
    };
    use crate::core::config::PlayMode;
    use crate::core::ntp::NtpClock;

    #[test]
    fn ai_midi_rename_validation_strips_extension_and_rejects_bad_names() {
        assert_eq!(
            normalize_ai_midi_stem("new song.mid").unwrap(),
            "new song"
        );
        assert_eq!(normalize_ai_midi_stem("  Take 2.MIDI ").unwrap(), "Take 2");
        assert!(normalize_ai_midi_stem("").is_err());
        assert!(normalize_ai_midi_stem("..").is_err());
        assert!(normalize_ai_midi_stem("a/b").is_err());
        assert!(normalize_ai_midi_stem("a:b").is_err());
        assert!(normalize_ai_midi_stem("name.").is_err());
        assert!(normalize_ai_midi_stem(".mid").is_err());
    }

    #[test]
    fn sequential_navigation_respects_mode_boundaries() {
        assert_eq!(
            navigate_candidates(PlayMode::List, 4, Some(0), 1),
            vec![1, 2, 3]
        );
        assert_eq!(
            navigate_candidates(PlayMode::List, 4, Some(3), 1),
            Vec::<usize>::new()
        );
        assert_eq!(
            navigate_candidates(PlayMode::ListLoop, 4, Some(3), 1),
            vec![0, 1, 2, 3]
        );
        assert_eq!(
            navigate_candidates(PlayMode::ListLoop, 4, Some(0), -1),
            vec![3, 2, 1, 0]
        );
        assert_eq!(
            navigate_candidates(PlayMode::Single, 4, Some(0), -1),
            vec![0]
        );
    }

    #[test]
    fn random_candidates_cover_all_items_without_immediate_repeat() {
        let list = navigate_candidates(PlayMode::Random, 6, Some(2), 1);
        let mut sorted = list.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![0, 1, 2, 3, 4, 5]);
        assert_ne!(list[0], 2);
    }

    #[test]
    fn playlist_names_are_unique() {
        let playlists = vec![
            Playlist { name: "默认列表".into(), files: vec![] },
            Playlist { name: "新列表".into(), files: vec![] },
            Playlist { name: "新列表 (2)".into(), files: vec![] },
        ];
        assert_eq!(unique_playlist_name(&playlists, "新列表"), "新列表 (3)");
        assert_eq!(unique_playlist_name(&playlists, "其他"), "其他");
    }

    #[test]
    fn schedule_parser_accepts_hhmmss_and_rejects_garbage() {
        assert_eq!(parse_schedule_input("99:99:99").unwrap_err().contains("超出范围"), true);
        assert!(parse_schedule_input("25:00:00").is_err());
        assert!(parse_schedule_input("not a time").is_err());
        assert!(parse_schedule_input("12:00").is_ok());
        let (target, _) = parse_schedule_input("23:59:59").unwrap();
        assert!(target > NtpClock::global().now_unix_ms());
    }
}
