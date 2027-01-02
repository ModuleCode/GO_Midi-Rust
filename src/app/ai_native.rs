//! Native Windows audio-to-MIDI transcription through the local MuScriptor
//! backend (https://github.com/muscriptor/muscriptor).
//!
//! MuScriptor is a Python/PyTorch model, so the desktop build talks to its
//! localhost HTTP API instead of embedding the model. Audio is streamed to the
//! local service only; the upstream `/transcribe` endpoint returns SSE events
//! and the finished Standard MIDI File as a base64 `transcription_complete`
//! event.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine as _;
use reqwest::blocking::Client;
use reqwest::blocking::multipart;
use serde_json::Value;

use super::NativeAiEvent;

const DEFAULT_BACKEND: &str = "http://127.0.0.1:8222";

fn report(sender: &Sender<NativeAiEvent>, stage: &str, progress: f32) {
    let _ = sender.send(NativeAiEvent::Progress {
        stage: stage.to_string(),
        progress: progress.clamp(0.0, 1.0),
    });
}

fn backend_url() -> String {
    std::env::var("GO_MIDI_MUSCRIPTOR_URL")
        .unwrap_or_else(|_| DEFAULT_BACKEND.to_string())
        .trim_end_matches('/')
        .to_string()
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
    let base = backend_url();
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
                    "无法连接本机 MuScriptor 后台（{base}）。请先运行 scripts\\start-muscriptor.ps1，并确认模型已加载。"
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
