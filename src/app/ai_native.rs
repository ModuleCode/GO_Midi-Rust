//! Native Windows audio-to-MIDI transcription through the local MuScriptor
//! backend (https://github.com/muscriptor/muscriptor).
//!
//! MuScriptor is Python/PyTorch, so it cannot be linked into Rust directly.
//! GO_MIDI! vendors its source under `third_party/muscriptor` and automatically
//! starts a private Python HTTP worker on the first click of「开始转换」. Audio
//! is sent only to that localhost worker; `/transcribe` returns SSE progress
//! and the finished Standard MIDI File as a base64 `transcription_complete`
//! event.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write as _};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use std::os::windows::process::CommandExt as _;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use reqwest::blocking::Client;
use reqwest::blocking::multipart;
use serde_json::Value;

use super::NativeAiEvent;
use crate::core::config::{AiDevice, AiModelSize};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn report(sender: &Sender<NativeAiEvent>, stage: &str, progress: f32) {
    let _ = sender.send(NativeAiEvent::Progress {
        stage: stage.to_string(),
        progress: progress.clamp(0.0, 1.0),
    });
}

struct ManagedBackend {
    base: String,
    model: AiModelSize,
    device: AiDevice,
    child: Child,
    generation: u64,
    active_requests: usize,
}

/// An acquired request against the managed backend. Dropping the lease releases
/// the MuScriptor process tree after the last active request ends, unless the
/// keep-resident setting is enabled.
struct BackendLease {
    base: String,
    generation: Option<u64>,
}

impl Drop for BackendLease {
    fn drop(&mut self) {
        if let Some(generation) = self.generation {
            release_backend_generation(generation);
        }
    }
}

fn next_backend_generation() -> u64 {
    static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);
    NEXT_GENERATION.fetch_add(1, Ordering::Relaxed)
}

fn managed_backend() -> &'static Mutex<Option<ManagedBackend>> {
    static BACKEND: OnceLock<Mutex<Option<ManagedBackend>>> = OnceLock::new();
    BACKEND.get_or_init(|| Mutex::new(None))
}

/// When enabled, releasing the last request leaves the loaded model resident
/// so the next conversion can reuse the same Python process.
static KEEP_BACKEND_RESIDENT: AtomicBool = AtomicBool::new(false);

/// Stop the interpreter and its launcher. The venv `Scripts/python.exe` is a
/// redirector: `Child::kill` only kills that small launcher and leaves the real
/// Python process (holding the model in memory) alive. `taskkill /T` terminates
/// the whole process tree; the fallback still cleans up the direct child on
/// other platforms.
fn terminate_backend_child(child: &mut Child) {
    #[cfg(windows)]
    {
        let pid = child.id().to_string();
        let _ = Command::new("taskkill.exe")
            .args(["/PID", &pid, "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub(crate) fn set_keep_backend_resident(enabled: bool) {
    KEEP_BACKEND_RESIDENT.store(enabled, Ordering::Relaxed);
    if !enabled {
        release_idle_backend();
    }
}

/// Release a resident backend that has no active requests (for example after
/// unchecking the "keep backend in memory" setting).
pub(crate) fn release_idle_backend() {
    let to_stop = {
        let mut slot = managed_backend()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let should_take = slot
            .as_ref()
            .is_some_and(|active| active.active_requests == 0);
        if should_take {
            slot.take()
        } else {
            None
        }
    };
    if let Some(mut backend) = to_stop {
        terminate_backend_child(&mut backend.child);
    }
}

fn release_backend_generation(generation: u64) {
    let to_stop = {
        let mut slot = managed_backend()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let should_release = match slot.as_mut() {
            Some(active) if active.generation == generation => {
                active.active_requests = active.active_requests.saturating_sub(1);
                active.active_requests == 0
                    && !KEEP_BACKEND_RESIDENT.load(Ordering::Relaxed)
            }
            _ => false,
        };
        if should_release {
            slot.take()
        } else {
            None
        }
    };
    if let Some(mut backend) = to_stop {
        terminate_backend_child(&mut backend.child);
    }
}

fn configured_backend_url() -> Option<String> {
    std::env::var("GO_MIDI_MUSCRIPTOR_URL")
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
}

fn backend_log_path() -> PathBuf {
    std::env::temp_dir().join("go-midi-muscriptor-backend.log")
}

fn push_unique_root(roots: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.as_os_str().is_empty() && !roots.contains(&path) {
        roots.push(path);
    }
}

fn candidate_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(root) = std::env::var_os("GO_MIDI_MUSCRIPTOR_ROOT") {
        push_unique_root(&mut roots, PathBuf::from(root));
    }
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            for ancestor in directory.ancestors().take(8) {
                push_unique_root(&mut roots, ancestor.to_path_buf());
                push_unique_root(&mut roots, ancestor.join("GO_Midi-Rust"));
            }
        }
    }
    push_unique_root(&mut roots, PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            // Development builds and packaging layouts may put the repo root
            // next to the executable directory instead of above it.
            push_unique_root(&mut roots, directory.join("GO_Midi-Rust"));
        }
    }
    roots
}

fn find_muscriptor_script() -> Option<PathBuf> {
    candidate_roots().into_iter().find_map(|root| {
        let script = root.join("backend").join("muscriptor_server.py");
        script.is_file().then_some(script)
    })
}

fn find_muscriptor_python() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("GO_MIDI_MUSCRIPTOR_PYTHON") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
    }
    for root in candidate_roots() {
        for relative in [
            ".venv-muscriptor/Scripts/python.exe",
            ".venv-muscriptor/bin/python",
            ".venv/Scripts/python.exe",
        ] {
            let python = root.join(relative);
            if python.is_file() {
                return Some(python);
            }
        }
    }
    let path = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&path) {
        for name in ["python.exe", "python"] {
            let python = directory.join(name);
            if python.is_file() {
                return Some(python);
            }
        }
    }
    None
}

fn choose_backend_port() -> Result<u16, String> {
    if let Ok(value) = std::env::var("GO_MIDI_MUSCRIPTOR_PORT") {
        if let Ok(port) = value.parse::<u16>() {
            return Ok(port);
        }
    }
    if TcpListener::bind(("127.0.0.1", 8222)).is_ok() {
        return Ok(8222);
    }
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| format!("找不到可用的本机 MuScriptor 端口：{error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("无法读取本机 MuScriptor 端口：{error}"))?
        .port();
    drop(listener);
    Ok(port)
}

fn backend_log_tail(path: &Path) -> String {
    let log = fs::read_to_string(path).unwrap_or_default();
    log.chars()
        .rev()
        .take(1600)
        .collect::<String>()
        .chars()
        .rev()
        .collect::<String>()
        .trim()
        .to_string()
}

fn backend_healthy(client: &Client, base: &str) -> bool {
    client
        .get(format!("{base}/health"))
        .send()
        .map(|response| response.status().is_success())
        .unwrap_or(false)
}

/// Acquire the backend for one transcription request, starting the vendored
/// MuScriptor worker on demand. The returned lease releases the Python process
/// tree after the last request finishes, so the large model does not stay
/// resident while the app is idle; the parent-pid watchdog remains a crash
/// fallback.
fn ensure_backend(
    sender: &Sender<NativeAiEvent>,
    model: AiModelSize,
    device: AiDevice,
) -> Result<BackendLease, String> {
    if let Some(base) = configured_backend_url() {
        return Ok(BackendLease {
            base,
            generation: None,
        });
    }

    let health = Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|error| format!("无法初始化 MuScriptor 后台健康检查客户端：{error}"))?;
    let mut slot = managed_backend()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(active) = slot.as_mut() {
        let still_running = active.child.try_wait().ok().flatten().is_none();
        if still_running
            && active.model == model
            && active.device == device
            && backend_healthy(&health, &active.base)
        {
            active.active_requests += 1;
            return Ok(BackendLease {
                base: active.base.clone(),
                generation: Some(active.generation),
            });
        }
    }
    if let Some(mut stale) = slot.take() {
        terminate_backend_child(&mut stale.child);
    }

    let script = find_muscriptor_script().ok_or_else(|| {
        "找不到 MuScriptor 后端源码（backend/muscriptor_server.py）。请在仓库根目录运行 scripts\\start-muscriptor.ps1 完成首次安装。".to_string()
    })?;
    let python = find_muscriptor_python().ok_or_else(|| {
        "找不到 MuScriptor 的 Python 环境（.venv-muscriptor）。请在仓库根目录运行 scripts\\start-muscriptor.ps1 完成首次安装。".to_string()
    })?;
    let port = choose_backend_port()?;
    let base = format!("http://127.0.0.1:{port}");
    let log_path = backend_log_path();
    report(
        sender,
        &format!(
            "正在启动 MuScriptor {}（{}）本机后台并加载模型…",
            model.key(),
            device.key().to_ascii_uppercase()
        ),
        0.01,
    );

    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|error| format!("无法创建 MuScriptor 后台日志（{}）：{error}", log_path.display()))?;
    let _ = writeln!(
        log,
        "\n--- GO_MIDI! starts MuScriptor {} ({}) backend on {base} at unix-ms {} ---",
        model.key(),
        device.key(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_millis())
            .unwrap_or(0)
    );
    let stderr = log
        .try_clone()
        .map_err(|error| format!("无法打开 MuScriptor 后台日志：{error}"))?;
    let mut command = Command::new(&python);
    command
        .arg(&script)
        .arg("--host")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--model")
        .arg(model.key())
        .arg("--device")
        .arg(device.cli())
        .arg("--parent-pid")
        .arg(std::process::id().to_string())
        .env("PYTHONUNBUFFERED", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(stderr));
    if let Ok(dtype) = std::env::var("GO_MIDI_MUSCRIPTOR_DTYPE") {
        if !dtype.trim().is_empty() {
            command.arg("--dtype").arg(dtype.trim());
        }
    } else if device == AiDevice::Gpu {
        // A 4 GB GTX 1650 cannot hold the large model in fp32; fp16 is the
        // practical default for GPU selections and is also faster.
        command.arg("--dtype").arg("float16");
    }
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command.spawn().map_err(|error| {
        format!(
            "无法启动 MuScriptor {} 后台（{}）：{error}",
            model.key(),
            python.display()
        )
    })?;

    let timeout = std::env::var("GO_MIDI_MUSCRIPTOR_START_TIMEOUT_SECS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or_else(|| Duration::from_secs(900));
    let started = Instant::now();
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|error| format!("无法检查 MuScriptor 后台状态：{error}"))?
        {
            let tail = backend_log_tail(&log_path);
            return Err(format!(
                "MuScriptor {model} 后台启动失败（{status}）。后台日志（{}）：{tail}",
                log_path.display(),
                model = model.key()
            ));
        }
        if backend_healthy(&health, &base) {
            let generation = next_backend_generation();
            *slot = Some(ManagedBackend {
                base: base.clone(),
                model,
                device,
                child,
                generation,
                active_requests: 1,
            });
            return Ok(BackendLease {
                base,
                generation: Some(generation),
            });
        }
        if started.elapsed() >= timeout {
            terminate_backend_child(&mut child);
            let tail = backend_log_tail(&log_path);
            return Err(format!(
                "MuScriptor {model} 后台在 {} 秒内未就绪。后台日志（{}）：{tail}",
                timeout.as_secs(),
                log_path.display(),
                model = model.key()
            ));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn client_id() -> &'static str {
    static CLIENT_ID: OnceLock<String> = OnceLock::new();
    CLIENT_ID
        .get_or_init(|| {
            let stamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|duration| duration.as_millis())
                .unwrap_or(0);
            format!("go-midi-desktop-{}-{stamp}", std::process::id())
        })
        .as_str()
}

fn server_detail(body: &str) -> String {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("detail")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .filter(|detail| !detail.is_empty())
        .unwrap_or_else(|| body.trim().to_string())
}

fn describe_http_error(status: u16, body: &str) -> String {
    let detail = server_detail(body);
    match status {
        413 => "音频超过 MuScriptor 后台 15 分钟的处理上限。".to_string(),
        503 => {
            if detail.is_empty() {
                "MuScriptor 后台正在处理另一首歌曲，请稍后重试。".to_string()
            } else {
                format!("MuScriptor 后台忙碌：{detail}")
            }
        }
        _ if detail.is_empty() => format!("MuScriptor 后台返回 HTTP {status}，但没有提供错误详情。"),
        _ => format!("MuScriptor 后台返回 HTTP {status}：{detail}"),
    }
}

/// Handle one `data:` payload from MuScriptor's `/transcribe` SSE stream.
///
/// Returns `Some(midi_bytes)` for `transcription_complete`; progress events
/// are forwarded to the UI, and note stream events are intentionally ignored.
fn handle_sse_payload(
    payload: &str,
    sender: &Sender<NativeAiEvent>,
) -> Result<Option<Vec<u8>>, String> {
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return Ok(None);
    };
    match value.get("type").and_then(Value::as_str) {
        Some("progress") => {
            let completed = value.get("completed").and_then(Value::as_u64).unwrap_or(0);
            let total = value
                .get("total")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .max(1);
            if completed >= total {
                report(sender, "正在检测节拍并整理 MIDI…", 0.92);
            } else {
                let fraction = (completed as f32 / total as f32).clamp(0.0, 1.0);
                report(
                    sender,
                    "MuScriptor 正在识别音符与乐器…",
                    0.04 + fraction * 0.86,
                );
            }
            Ok(None)
        }
        Some("transcription_complete") => {
            let encoded = value
                .get("data")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let bytes = BASE64_STANDARD
                .decode(encoded)
                .map_err(|error| format!("MuScriptor 返回的 MIDI 数据无法解码：{error}"))?;
            if bytes.is_empty() {
                return Err("MuScriptor 返回了空 MIDI 文件。".to_string());
            }
            Ok(Some(bytes))
        }
        _ => Ok(None),
    }
}

/// Upload one audio file to the local MuScriptor backend and report progress.
pub(crate) fn transcribe_file(
    path: &Path,
    midi_name: String,
    sender: Sender<NativeAiEvent>,
    model: AiModelSize,
    device: AiDevice,
) {
    if let Err(message) = run(path, &midi_name, &sender, model, device) {
        let _ = sender.send(NativeAiEvent::Failed { message });
    }
}

fn run(
    path: &Path,
    midi_name: &str,
    sender: &Sender<NativeAiEvent>,
    model: AiModelSize,
    device: AiDevice,
) -> Result<(), String> {
    let backend = ensure_backend(sender, model, device)?;
    let base = &backend.base;
    report(
        sender,
        "正在上传音频到本机 MuScriptor 后台…",
        0.01,
    );
    let client = Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(1800))
        .build()
        .map_err(|error| format!("无法初始化 MuScriptor HTTP 客户端：{error}"))?;
    let form = multipart::Form::new()
        .text("detect_tempo", "best-effort")
        .file("file", path)
        .map_err(|error| format!("无法打开要上传的音频文件：{error}"))?;
    let response = client
        .post(format!("{base}/transcribe"))
        .header("X-Client-Id", client_id())
        .multipart(form)
        .send()
        .map_err(|error| {
            if error.is_connect() {
                format!(
                    "无法连接本机 MuScriptor 后台（{base}）。请查看后台日志 {}。也可运行 scripts\\start-muscriptor.ps1 手动排查模型加载。",
                    backend_log_path().display()
                )
            } else {
                format!("向 MuScriptor 后台发送音频失败：{error}")
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().unwrap_or_default();
        return Err(describe_http_error(status.as_u16(), &body));
    }

    report(sender, "MuScriptor 正在识别音符与乐器…", 0.04);
    let reader = BufReader::new(response);
    for line in reader.lines() {
        let line = line.map_err(|error| format!("读取 MuScriptor 响应失败：{error}"))?;
        let Some(payload) = line.strip_prefix("data:") else {
            continue;
        };
        let payload = payload.trim_start();
        if payload.is_empty() {
            continue;
        }
        if let Some(bytes) = handle_sse_payload(payload, sender)? {
            let _ = sender.send(NativeAiEvent::Done {
                midi_name: midi_name.to_string(),
                bytes,
            });
            return Ok(());
        }
    }
    Err("MuScriptor 后台在返回 MIDI 前中断了响应，请查看后台窗口日志。".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn forwards_muscriptor_progress_events() {
        let (sender, receiver) = mpsc::channel();
        let payload = r#"{"type":"progress","completed":2,"total":5}"#;
        assert!(handle_sse_payload(payload, &sender).unwrap().is_none());
        match receiver.try_recv().expect("progress event") {
            NativeAiEvent::Progress { stage, progress } => {
                assert_eq!(stage, "MuScriptor 正在识别音符与乐器…");
                assert!((progress - 0.04 - 0.4 * 0.86).abs() < 0.001);
            }
            _ => panic!("expected progress event"),
        }
    }

    #[test]
    fn decodes_muscriptor_completion_midi() {
        let (sender, _receiver) = mpsc::channel();
        let encoded = BASE64_STANDARD.encode(b"four-byte-midi");
        let payload = format!(r#"{{"type":"transcription_complete","data":"{encoded}"}}"#);
        let bytes = handle_sse_payload(&payload, &sender)
            .unwrap()
            .expect("completion MIDI");
        assert_eq!(bytes, b"four-byte-midi");
        let payload = r#"{"type":"transcription_complete","data":"%%%"}"#;
        assert!(handle_sse_payload(payload, &sender).is_err());
    }
}
