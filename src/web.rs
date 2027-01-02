//! Browser entry point for the GPUI Kit single-threaded WebAssembly build.

use std::borrow::Cow;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::web::{CanvasFontFallback, WebBackendPreference, WebPlatform};
use gpui_kit::{prelude::*, *};
use wasm_bindgen::prelude::*;

use crate::app::AppView;
use crate::core::config::ConfigStore;
use crate::theme::apply_theme;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_name = __goMidiChooseMidiFiles)]
    fn js_choose_midi_files();

    #[wasm_bindgen(js_name = __goMidiAudioEvent)]
    fn js_audio_event(is_on: bool, pitch: u8, channel: u8, velocity: u8, program: u8);

    #[wasm_bindgen(js_name = __goMidiAudioReset)]
    fn js_audio_reset();

    #[wasm_bindgen(js_name = __goMidiChooseAiSong)]
    fn js_choose_ai_song();

    #[wasm_bindgen(js_name = __goMidiStartAiTranscription)]
    fn js_start_ai_transcription();

    #[wasm_bindgen(js_name = __goMidiCancelAiTranscription)]
    fn js_cancel_ai_transcription();
}

#[derive(Debug)]
pub(crate) enum WebAiEvent {
    Selected { name: String },
    Started { name: String },
    Progress { value: f32, stage: String },
    Done { midi_name: String, bytes: Vec<u8> },
    Failed { message: String },
}

thread_local! {
    static APPLICATION: RefCell<Option<ApplicationHandle>> = const { RefCell::new(None) };
    static PENDING_MIDI_IMPORTS: RefCell<Vec<(String, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    static PENDING_AI_EVENTS: RefCell<Vec<WebAiEvent>> = const { RefCell::new(Vec::new()) };
}

/// Opens the browser's file picker for MIDI files. The picker callback in
/// `web/main.js` sends the chosen file's bytes back via `enqueueMidiImport`.
pub(crate) fn choose_midi_files() {
    js_choose_midi_files();
}

pub(crate) fn web_audio_event(
    is_on: bool,
    pitch: u8,
    channel: u8,
    velocity: u8,
    program: u8,
) {
    js_audio_event(is_on, pitch, channel, velocity, program);
}

pub(crate) fn web_audio_reset() {
    js_audio_reset();
}

pub(crate) fn choose_ai_song() {
    js_choose_ai_song();
}

pub(crate) fn start_ai_transcription() {
    js_start_ai_transcription();
}

pub(crate) fn cancel_ai_transcription() {
    js_cancel_ai_transcription();
}

pub(crate) fn take_web_ai_events() -> Vec<WebAiEvent> {
    PENDING_AI_EVENTS.with(|events| events.borrow_mut().split_off(0))
}

#[wasm_bindgen(js_name = aiTranscriptionSelected)]
pub fn ai_transcription_selected(name: &str) {
    PENDING_AI_EVENTS.with(|events| {
        events.borrow_mut().push(WebAiEvent::Selected {
            name: name.to_owned(),
        });
    });
}

#[wasm_bindgen(js_name = aiTranscriptionStarted)]
pub fn ai_transcription_started(name: &str) {
    PENDING_AI_EVENTS.with(|events| {
        events.borrow_mut().push(WebAiEvent::Started {
            name: name.to_owned(),
        });
    });
}

#[wasm_bindgen(js_name = aiTranscriptionProgress)]
pub fn ai_transcription_progress(value: f32, stage: &str) {
    PENDING_AI_EVENTS.with(|events| {
        events.borrow_mut().push(WebAiEvent::Progress {
            value: value.clamp(0.0, 1.0),
            stage: stage.to_owned(),
        });
    });
}

#[wasm_bindgen(js_name = aiTranscriptionFinished)]
pub fn ai_transcription_finished(midi_name: &str, bytes: &[u8]) {
    PENDING_AI_EVENTS.with(|events| {
        events.borrow_mut().push(WebAiEvent::Done {
            midi_name: midi_name.to_owned(),
            bytes: bytes.to_vec(),
        });
    });
}

#[wasm_bindgen(js_name = aiTranscriptionFailed)]
pub fn ai_transcription_failed(message: &str) {
    PENDING_AI_EVENTS.with(|events| {
        events.borrow_mut().push(WebAiEvent::Failed {
            message: message.to_owned(),
        });
    });
}

pub(crate) fn take_pending_midi_imports() -> Vec<(String, Vec<u8>)> {
    PENDING_MIDI_IMPORTS.with(|pending| pending.borrow_mut().split_off(0))
}

/// Called by `web/main.js` after `File.arrayBuffer()` resolves. Files stay
/// queued until the next 33 ms UI poll parses them into playlist entries.
#[wasm_bindgen(js_name = enqueueMidiImport)]
pub fn enqueue_midi_import(name: &str, data: &[u8]) {
    PENDING_MIDI_IMPORTS.with(|pending| {
        pending.borrow_mut().push((name.to_owned(), data.to_vec()));
    });
}

// GPUI Kit's default Web `Assets` fetches SVGs asynchronously with reqwest.
// Embed the component defaults and every icon used by this app instead, so
// no icon request can fail or arrive after the first frame. Update this list
// when adding a new `IconName::...` variant to the application.
gpui_kit::assets::icon_assets!(
    WebAssets,
    [
        ALargeSmall, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Asterisk, Ban, Battery,
        BatteryCharging, BatteryFull, BatteryLow, BatteryMedium, BatteryWarning, Bell, BookOpen,
        Bot, Building2, Calendar, CaseSensitive, ChartPie, Check, ChevronDown, ChevronLeft,
        ChevronRight, ChevronUp, ChevronsUpDown, CircleAlert, CircleCheck, CircleUser, CircleX,
        Close, Copy, Cpu, Dash, Delete, Ellipsis, EllipsisVertical, ExternalLink, Eye, EyeOff,
        File, FileText, Folder, FolderClosed, FolderOpen, Frame, GalleryVerticalEnd, Gauge, Github,
        Globe, HardDrive, Heart, HeartOff, Inbox, Info, Inspector, LayoutDashboard, Loader,
        LoaderCircle, Map, Maximize, MemoryStick, Menu, Mic, Minimize, Minus, Moon, Music, Music2,
        Network, Palette, PanelBottom, PanelBottomOpen, PanelLeft, PanelLeftClose, PanelLeftOpen,
        PanelRight, PanelRightClose, PanelRightOpen, Pause, Play, Plus, Redo, Redo2, RefreshCw,
        Regex, Replace, ResizeCorner, RotateCw, Search, Settings, Settings2, SlidersHorizontal,
        SortAscending, SortDescending, Square, SquareTerminal, Star, StarFill, StarOff, Sun,
        ThumbsDown, ThumbsUp, Trash, TriangleAlert, Undo, Undo2, User, Volume2, VolumeX, WholeWord, WindowClose,
        WindowMaximize, WindowMinimize, WindowRestore,
    ]
);

fn web_application() -> Application {
    let platform = Rc::new(WebPlatform::new_with_backend_and_font_fallback(
        false,
        WebBackendPreference::Auto,
        CanvasFontFallback::EmojiAndCjk,
    ));
    let http_client = Arc::new(platform.fetch_http_client());
    Application::with_platform(platform).with_http_client(http_client)
}

/// Starts the single-page application. The generated wasm-bindgen glue calls
/// this after awaiting `init()`; keep its handle alive for the page lifetime.
#[wasm_bindgen]
pub fn run() {
    gpui_kit::platform::web_init();

    let app = web_application().with_assets(WebAssets);

    let handle = app.run_embedded(|cx| {
        let fonts = vec![
            Cow::Borrowed(include_bytes!("../web/fonts/Inter-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../web/fonts/JetBrainsMono-Regular.ttf").as_slice()),
            // Static Noto Sans SC faces give GPUI's weight matcher real 400/500/600/700
            // glyphs instead of the old Thin-only face.
            Cow::Borrowed(include_bytes!("../web/fonts/NotoSansSC-Regular.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../web/fonts/NotoSansSC-Medium.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../web/fonts/NotoSansSC-SemiBold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../web/fonts/NotoSansSC-Bold.ttf").as_slice()),
            Cow::Borrowed(include_bytes!("../web/fonts/IBMPlexSans-Regular.ttf").as_slice()),
        ];
        cx.text_system().add_fonts(fonts).expect("load Web fonts");

        gpui_kit::init(cx);
        apply_theme(cx);

        let store = ConfigStore::discover();
        // The browser has no usable desktop config directory on first run.
        // Start from the built-in (FF14) keymap and an empty playlist instead
        // of reporting a filesystem error in the status bar.
        let mut config = crate::core::config::AppConfig::default();
        config.sanitize();

        let opening = open_window(WindowOptions::default(), cx, move |window, cx| {
            window.set_window_title("GO_MIDI! · Rust Studio");
            cx.new(|cx| {
                AppView::new(
                    window,
                    cx,
                    store.clone(),
                    config.clone(),
                    None,
                )
            })
        });
        cx.spawn(async move |_| {
            let _ = opening.await?;
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    APPLICATION.with(|application| *application.borrow_mut() = Some(handle));
}
