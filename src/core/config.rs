//! 可移植的 `config.ini` 读写与默认配置。
//!
//! 新版本使用清晰的 `[General]` / `[Channel_0]` / `[Playlist_0]` 分组，
//! 字段名与 README 的示例保持一致；窗口句柄不落盘，只在运行时解析。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use super::keymap::{KEYMAP_FF14_ID, builtin_name};
use super::planner::{ChannelConfig, PlaybackOptions, WindowTarget};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayMode {
    #[default]
    Single,
    SingleLoop,
    List,
    ListLoop,
    Random,
}

impl PlayMode {
    pub const ALL: [PlayMode; 5] = [
        PlayMode::Single,
        PlayMode::SingleLoop,
        PlayMode::List,
        PlayMode::ListLoop,
        PlayMode::Random,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PlayMode::Single => "单曲播放",
            PlayMode::SingleLoop => "单曲循环",
            PlayMode::List => "列表播放",
            PlayMode::ListLoop => "列表循环",
            PlayMode::Random => "随机播放",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            PlayMode::Single => "单曲",
            PlayMode::SingleLoop => "单曲循环",
            PlayMode::List => "列表",
            PlayMode::ListLoop => "列表循环",
            PlayMode::Random => "随机",
        }
    }

    pub fn next(self) -> Self {
        match self {
            PlayMode::Single => PlayMode::SingleLoop,
            PlayMode::SingleLoop => PlayMode::List,
            PlayMode::List => PlayMode::ListLoop,
            PlayMode::ListLoop => PlayMode::Random,
            PlayMode::Random => PlayMode::Single,
        }
    }

    fn key(self) -> &'static str {
        match self {
            PlayMode::Single => "single",
            PlayMode::SingleLoop => "single-loop",
            PlayMode::List => "list",
            PlayMode::ListLoop => "list-loop",
            PlayMode::Random => "random",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "single" | "单曲播放" => Some(PlayMode::Single),
            "single-loop" | "单曲循环" => Some(PlayMode::SingleLoop),
            "list" | "列表播放" => Some(PlayMode::List),
            "list-loop" | "列表循环" => Some(PlayMode::ListLoop),
            "random" | "随机播放" => Some(PlayMode::Random),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Playlist {
    pub name: String,
    pub files: Vec<String>,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            name: "默认列表".into(),
            files: Vec::new(),
        }
    }
}

impl Playlist {
    pub fn add_file(&mut self, path: impl Into<String>) -> bool {
        let path = path.into();
        if path.is_empty() || self.files.iter().any(|item| item == &path) {
            return false;
        }
        self.files.push(path);
        true
    }

    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from >= self.files.len() || to >= self.files.len() || from == to {
            return false;
        }
        let item = self.files.remove(from);
        self.files.insert(to, item);
        true
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiDevice {
    #[default]
    Cpu,
    Gpu,
}

impl AiDevice {
    pub fn key(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
        }
    }

    pub fn cli(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "cuda",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "cpu" => Some(Self::Cpu),
            "gpu" | "cuda" => Some(Self::Gpu),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AiModelSize {
    Small,
    Medium,
    #[default]
    Large,
}

impl AiModelSize {
    pub fn key(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Medium => "medium",
            Self::Large => "large",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "small" => Some(Self::Small),
            "medium" => Some(Self::Medium),
            "large" => Some(Self::Large),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    pub format_version: u32,
    pub play_mode: PlayMode,
    pub decompose: bool,
    pub speed: f64,
    /// 仅用于定时播放的提前触发量，单位毫秒。
    pub latency_comp_ms: u64,
    pub pitch_min: u8,
    pub pitch_max: u8,
    pub channels: Vec<ChannelConfig>,
    pub playlists: Vec<Playlist>,
    pub current_playlist: usize,
    pub last_file: Option<String>,
    /// 内置 id 或 `keymaps/` 下文件路径。为空时使用内置 FF14。
    pub keymap_source: String,
    pub keymap_name: String,
    pub window_width: f32,
    pub window_height: f32,
    /// MuScriptor 推理设备与模型大小，供「开始转换」步骤的 Toggle 选择使用。
    pub ai_device: AiDevice,
    pub ai_model: AiModelSize,
    /// Absolute paths of files written by the AI transcription editor. Persisted
    /// separately from filenames so user renames keep the "AI转换" tag.
    pub ai_generated_files: Vec<String>,
    /// Keep the MuScriptor Python process/model resident after a conversion.
    pub ai_keep_backend_in_memory: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            format_version: 4,
            play_mode: PlayMode::Single,
            decompose: false,
            speed: 1.0,
            latency_comp_ms: 0,
            pitch_min: 48,
            pitch_max: 84,
            channels: ChannelConfig::default_channels(),
            playlists: vec![Playlist::default()],
            current_playlist: 0,
            last_file: None,
            keymap_source: KEYMAP_FF14_ID.into(),
            keymap_name: builtin_name(KEYMAP_FF14_ID).into(),
            window_width: 1080.0,
            window_height: 660.0,
            ai_device: AiDevice::Cpu,
            ai_model: AiModelSize::Large,
            ai_generated_files: Vec::new(),
            ai_keep_backend_in_memory: false,
        }
    }
}

impl AppConfig {
    pub fn options(&self) -> PlaybackOptions {
        PlaybackOptions {
            min_pitch: self.pitch_min,
            max_pitch: self.pitch_max,
            decompose: self.decompose,
        }
    }

    pub fn current_playlist(&self) -> Option<&Playlist> {
        self.playlists.get(self.current_playlist)
    }

    pub fn current_playlist_mut(&mut self) -> Option<&mut Playlist> {
        self.playlists.get_mut(self.current_playlist)
    }

    pub fn sanitize(&mut self) {
        if self.channels.is_empty() {
            self.channels.push(ChannelConfig {
                enabled: true,
                ..ChannelConfig::default()
            });
        }
        if self.playlists.is_empty() {
            self.playlists.push(Playlist::default());
        }
        self.current_playlist = self.current_playlist.min(self.playlists.len() - 1);
        if self.pitch_min > self.pitch_max {
            std::mem::swap(&mut self.pitch_min, &mut self.pitch_max);
        }
        if !self.speed.is_finite() {
            self.speed = 1.0;
        }
        self.speed = self.speed.clamp(0.1, 100.0);
        if self.window_width < 900.0 || !self.window_width.is_finite() {
            self.window_width = 1080.0;
        }
        if self.window_height < 560.0 || !self.window_height.is_finite() {
            self.window_height = 660.0;
        }
        if self.keymap_source.is_empty() {
            self.keymap_source = KEYMAP_FF14_ID.into();
            self.keymap_name = builtin_name(KEYMAP_FF14_ID).into();
        }
        if self.keymap_name.is_empty() {
            self.keymap_name = builtin_name(&self.keymap_source).into();
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConfigStore {
    pub path: PathBuf,
    pub keymaps_dir: PathBuf,
}

impl ConfigStore {
    pub fn discover() -> Self {
        let base = if let Some(dir) = std::env::var_os("GO_MIDI_CONFIG_DIR") {
            PathBuf::from(dir)
        } else {
            std::env::current_exe()
                .ok()
                .and_then(|path| path.parent().map(Path::to_path_buf))
                .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
        };
        Self::in_dir(base)
    }

    pub fn in_dir(base: impl AsRef<Path>) -> Self {
        let base = base.as_ref();
        Self {
            path: base.join("config.ini"),
            keymaps_dir: base.join("keymaps"),
        }
    }

    pub fn load(&self) -> (AppConfig, Option<String>) {
        match std::fs::read(&self.path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                match parse_config(&text) {
                    Ok(mut config) => {
                        config.sanitize();
                        (config, None)
                    }
                    Err(error) => (
                        AppConfig::default(),
                        Some(format!("config.ini 读取失败，已使用默认配置：{error}")),
                    ),
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (AppConfig::default(), None)
            }
            Err(error) => (
                AppConfig::default(),
                Some(format!("config.ini 无法读取，已使用默认配置：{error}")),
            ),
        }
    }

    pub fn save(&self, config: &AppConfig) -> Result<()> {
        // The browser build is intentionally in-memory: keep the shared UI
        // state updates quiet instead of surfacing a wasm fs error toast.
        if cfg!(target_family = "wasm") {
            return Ok(());
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serialize_config(config);
        let temp = self.path.with_extension("ini.tmp");
        std::fs::write(&temp, text)
            .with_context(|| format!("无法写入临时配置：{}", temp.display()))?;
        std::fs::rename(&temp, &self.path)
            .with_context(|| format!("无法替换配置：{}", self.path.display()))?;
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
struct IniDocument {
    sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniDocument {
    fn parse(text: &str) -> Result<Self> {
        let mut doc = Self::default();
        let mut current = String::new();
        for (line_number, raw) in text.lines().enumerate() {
            let line = raw.trim().trim_start_matches('\u{FEFF}');
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                let Some(close) = line.find(']') else {
                    anyhow::bail!("第 {} 行分组缺少 ]", line_number + 1);
                };
                current = line[1..close].trim().to_owned();
                doc.sections.entry(current.clone()).or_default();
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                anyhow::bail!("第 {} 行缺少等号", line_number + 1);
            };
            doc.sections
                .entry(current.clone())
                .or_default()
                .insert(key.trim().to_owned(), value.trim().to_owned());
        }
        Ok(doc)
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.sections
            .get(section)
            .and_then(|entries| entries.get(key))
            .map(String::as_str)
    }

    fn get_i64(&self, section: &str, key: &str) -> Option<i64> {
        self.get(section, key)?.trim().parse().ok()
    }

    fn get_bool(&self, section: &str, key: &str) -> Option<bool> {
        let value = self.get(section, key)?.trim().to_ascii_lowercase();
        match value.as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        }
    }
}

fn parse_config(text: &str) -> Result<AppConfig> {
    let doc = IniDocument::parse(text)?;
    let mut config = AppConfig::default();
    const G: &str = "General";
    if let Some(mode) = doc.get(G, "PlayMode").and_then(PlayMode::parse) {
        config.play_mode = mode;
    }
    if let Some(value) = doc.get_bool(G, "Decompose") {
        config.decompose = value;
    }
    if let Some(value) = doc.get(G, "Speed").and_then(|s| s.parse::<f64>().ok()) {
        config.speed = value;
    }
    if let Some(value) = doc.get_i64(G, "LatencyCompMs") {
        config.latency_comp_ms = value.max(0) as u64;
    } else if let Some(value) = doc.get_i64(G, "LatencyComp") {
        config.latency_comp_ms = value.max(0) as u64;
    }
    if let Some(value) = doc.get_i64(G, "PitchMin") {
        config.pitch_min = value.clamp(0, 127) as u8;
    }
    if let Some(value) = doc.get_i64(G, "PitchMax") {
        config.pitch_max = value.clamp(0, 127) as u8;
    }
    if let Some(value) = doc.get(G, "Keymap") {
        if !value.is_empty() {
            config.keymap_source = value.to_owned();
        }
    }
    if let Some(value) = doc.get(G, "KeymapName") {
        config.keymap_name = value.to_owned();
    }
    if let Some(value) = doc.get(G, "LastFile") {
        if !value.is_empty() {
            config.last_file = Some(value.to_owned());
        }
    }
    if let Some(value) = doc.get(G, "CurrentPlaylist").and_then(|s| s.parse::<usize>().ok()) {
        config.current_playlist = value;
    }
    if let Some(value) = doc.get(G, "WindowWidth").and_then(|s| s.parse::<f32>().ok()) {
        config.window_width = value;
    }
    if let Some(value) = doc.get(G, "WindowHeight").and_then(|s| s.parse::<f32>().ok()) {
        config.window_height = value;
    }
    if let Some(device) = doc.get(G, "AIDevice").and_then(AiDevice::parse) {
        config.ai_device = device;
    }
    if let Some(model) = doc.get(G, "AIModel").and_then(AiModelSize::parse) {
        config.ai_model = model;
    }
    if let Some(value) = doc.get_bool(G, "AIKeepBackend") {
        config.ai_keep_backend_in_memory = value;
    }
    let ai_generated_count = doc
        .get_i64("AIGenerated", "Count")
        .unwrap_or(0)
        .clamp(0, 100_000) as usize;
    for index in 0..ai_generated_count {
        if let Some(path) = doc.get("AIGenerated", &format!("File_{index}")) {
            if !path.is_empty() && !config.ai_generated_files.iter().any(|item| item == path) {
                config.ai_generated_files.push(path.to_owned());
            }
        }
    }
    // v4 起默认显示 4 个通道并使用对应的紧凑窗口高度。旧配置里保存的窗口尺寸只来自
    // 旧默认值，升级时迁移为新的 1080×660；其余用户配置保持不动。
    let saved_version = doc
        .get(G, "FormatVersion")
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(2);
    if saved_version < 4 {
        let compact = AppConfig::default();
        config.window_width = compact.window_width;
        config.window_height = compact.window_height;
    }
    config.format_version = 4;

    // 通道数量随曲目动态变化，配置文件里可能保存了超过初始 1 个、甚至超过 8 个的通道。
    let max_channel_index = doc
        .sections
        .keys()
        .filter_map(|name| name.strip_prefix("Channel_")?.parse::<usize>().ok())
        .filter(|index| *index < 4096)
        .max();
    if let Some(max_channel_index) = max_channel_index {
        while config.channels.len() <= max_channel_index {
            config.channels.push(ChannelConfig::default());
        }
    }

    for (index, channel) in config.channels.iter_mut().enumerate() {
        let section = format!("Channel_{index}");
        if !doc.sections.contains_key(&section) {
            continue;
        }
        // 新配置中显式写入的 Enabled 才覆盖默认；其它字段默认不变。
        if let Some(value) = doc.get_bool(&section, "Enabled") {
            channel.enabled = value;
        }
        if let Some(value) = doc.get_i64(&section, "Transpose") {
            channel.transpose = value.clamp(-127, 127) as i32;
        }
        if let Some(value) = doc.get_bool(&section, "AutoTranspose") {
            channel.auto_transpose = value;
        }
        if let Some(value) = doc.get_i64(&section, "Track") {
            channel.track = (value >= 0).then_some(value as usize);
        }
        if let Some(title) = doc.get(&section, "WindowTitle") {
            if !title.is_empty() {
                channel.window = Some(WindowTarget {
                    title: title.to_owned(),
                    pid: doc
                        .get_i64(&section, "WindowPID")
                        .unwrap_or(0)
                        .max(0) as u32,
                    process: doc.get(&section, "ProcessName").unwrap_or("").to_owned(),
                    hwnd: 0,
                });
            }
        }
    }

    let playlist_count = doc
        .get_i64("Playlists", "Count")
        .unwrap_or(0)
        .max(0) as usize;
    if playlist_count > 0 {
        let mut playlists = Vec::new();
        for index in 0..playlist_count {
            let section = format!("Playlist_{index}");
            let name = doc
                .get(&section, "Name")
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("列表 {}", index + 1));
            let file_count = doc
                .get_i64(&section, "FileCount")
                .unwrap_or(0)
                .max(0) as usize;
            let mut files = Vec::new();
            for file_index in 0..file_count {
                if let Some(path) = doc.get(&section, &format!("File_{file_index}")) {
                    if !path.is_empty() && !files.iter().any(|item| item == path) {
                        files.push(path.to_owned());
                    }
                }
            }
            playlists.push(Playlist { name, files });
        }
        if !playlists.is_empty() {
            config.playlists = playlists;
        }
    }
    if let Some(value) = doc.get_i64("Playlists", "CurrentIndex") {
        config.current_playlist = value.max(0) as usize;
    }
    config.sanitize();
    Ok(config)
}

pub fn serialize_config(config: &AppConfig) -> String {
    let mut out = String::new();
    out.push_str("; GO_MIDI! Rust / GPUI Kit 配置文件\n");
    out.push_str("; 可直接编辑；WindowTitle / ProcessName 用于重新定位目标窗口。\n\n");
    out.push_str("[General]\n");
    out.push_str(&format!("FormatVersion={}\n", config.format_version.max(4)));
    out.push_str(&format!("PlayMode={}\n", config.play_mode.key()));
    out.push_str(&format!("Decompose={}\n", bool_int(config.decompose)));
    out.push_str(&format!("Speed={}\n", config.speed));
    out.push_str(&format!("LatencyCompMs={}\n", config.latency_comp_ms));
    out.push_str(&format!("PitchMin={}\n", config.pitch_min));
    out.push_str(&format!("PitchMax={}\n", config.pitch_max));
    out.push_str(&format!("Keymap={}\n", config.keymap_source));
    out.push_str(&format!("KeymapName={}\n", config.keymap_name));
    out.push_str(&format!("CurrentPlaylist={}\n", config.current_playlist));
    out.push_str(&format!("WindowWidth={}\n", config.window_width));
    out.push_str(&format!("WindowHeight={}\n", config.window_height));
    out.push_str(&format!("AIDevice={}\n", config.ai_device.key()));
    out.push_str(&format!("AIModel={}\n", config.ai_model.key()));
    out.push_str(&format!(
        "AIKeepBackend={}\n",
        bool_int(config.ai_keep_backend_in_memory)
    ));
    if let Some(last_file) = &config.last_file {
        out.push_str(&format!("LastFile={last_file}\n"));
    }
    out.push('\n');

    for (index, channel) in config.channels.iter().enumerate() {
        out.push_str(&format!("[Channel_{index}]\n"));
        out.push_str(&format!("Enabled={}\n", bool_int(channel.enabled)));
        out.push_str(&format!("AutoTranspose={}\n", bool_int(channel.auto_transpose)));
        out.push_str(&format!("Transpose={}\n", channel.transpose));
        out.push_str(&format!(
            "Track={}\n",
            channel.track.map(|value| value as i64).unwrap_or(-1)
        ));
        if let Some(window) = &channel.window {
            out.push_str(&format!("WindowTitle={}\n", clean_value(&window.title)));
            out.push_str(&format!("WindowPID={}\n", window.pid));
            out.push_str(&format!("ProcessName={}\n", clean_value(&window.process)));
        }
        out.push('\n');
    }

    out.push_str("[Playlists]\n");
    out.push_str(&format!("Count={}\n", config.playlists.len()));
    out.push_str(&format!("CurrentIndex={}\n\n", config.current_playlist));
    for (index, playlist) in config.playlists.iter().enumerate() {
        out.push_str(&format!("[Playlist_{index}]\n"));
        out.push_str(&format!("Name={}\n", clean_value(&playlist.name)));
        out.push_str(&format!("FileCount={}\n", playlist.files.len()));
        for (file_index, path) in playlist.files.iter().enumerate() {
            out.push_str(&format!("File_{file_index}={}\n", clean_value(path)));
        }
        out.push('\n');
    }
    if !config.ai_generated_files.is_empty() {
        out.push_str("[AIGenerated]\n");
        out.push_str(&format!("Count={}\n", config.ai_generated_files.len()));
        for (index, path) in config.ai_generated_files.iter().enumerate() {
            out.push_str(&format!("File_{index}={}\n", clean_value(path)));
        }
    }
    out
}

fn bool_int(value: bool) -> u8 {
    if value { 1 } else { 0 }
}

fn clean_value(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_product_spec() {
        let config = AppConfig::default();
        assert_eq!(config.channels.len(), 1);
        assert!(config.channels[0].enabled);
        assert_eq!(config.pitch_min, 48);
        assert_eq!(config.pitch_max, 84);
        assert_eq!(config.play_mode, PlayMode::Single);
        assert_eq!(config.current_playlist().unwrap().name, "默认列表");
        assert!(!config.decompose);
        assert_eq!(config.ai_device, AiDevice::Cpu);
        assert_eq!(config.ai_model, AiModelSize::Large);
        assert!(!config.ai_keep_backend_in_memory);
    }

    #[test]
    fn config_roundtrips_all_fields_and_unicode_paths() {
        let mut config = AppConfig::default();
        config.play_mode = PlayMode::Random;
        config.decompose = true;
        config.speed = 2.5;
        config.latency_comp_ms = 85;
        config.pitch_min = 55;
        config.pitch_max = 79;
        config.channels[0].window = Some(WindowTarget::new(0, "原神 = 测试", 4200, "YuanShen.exe"));
        config.channels[0].track = Some(2);
        config.channels[0].transpose = -3;
        config.channels[0].auto_transpose = false;
        config.playlists = vec![
            Playlist {
                name: "周杰伦 / 夜曲".into(),
                files: vec![r"D:\音乐\测试 曲目.mid".into(), r"D:\a=b\song.mid".into()],
            },
            Playlist { name: "空列表".into(), files: vec![] },
        ];
        config.current_playlist = 1;
        config.last_file = Some(r"D:\音乐\测试 曲目.mid".into());
        config.keymap_source = "keymaps/my 自定义.txt".into();
        config.keymap_name = "我的映射".into();
        config.ai_device = AiDevice::Gpu;
        config.ai_model = AiModelSize::Small;
        config.ai_keep_backend_in_memory = true;
        config.ai_generated_files = vec![
            r"D:\音乐\AI 生成 曲目.mid".into(),
            r"D:\音乐\测试 曲目.mid".into(),
        ];
        let text = serialize_config(&config);
        let mut parsed = parse_config(&text).unwrap();
        parsed.sanitize();
        config.sanitize();
        assert_eq!(parsed, config);
        // 句柄永远不写进文件。
        assert!(!text.contains("hwnd"));
    }

    #[test]
    fn config_roundtrips_more_than_eight_dynamic_channels() {
        let mut config = AppConfig::default();
        while config.channels.len() < 14 {
            config.channels.push(ChannelConfig::default());
        }
        config.channels[13].enabled = true;
        config.channels[13].window =
            Some(WindowTarget::new(0, "动态通道窗口", 4242, "dynamic.exe"));
        config.channels[13].track = Some(12);
        let text = serialize_config(&config);
        let mut parsed = parse_config(&text).unwrap();
        parsed.sanitize();
        config.sanitize();
        assert_eq!(parsed, config);
        assert_eq!(parsed.channels.len(), 14);
    }

    #[test]
    fn legacy_chinese_play_mode_is_accepted() {
        let config = parse_config("[General]\nPlayMode=列表循环\nDecompose=1\n[Channel_0]\nEnabled=0\n").unwrap();
        assert_eq!(config.play_mode, PlayMode::ListLoop);
        assert!(config.decompose);
        assert!(!config.channels[0].enabled);
    }

    #[test]
    fn bad_ini_reports_line_instead_of_panicking() {
        assert!(parse_config("[General]\nbroken").is_err());
    }
}
