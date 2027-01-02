//! MidiShow 在线搜索与下载。
//!
//! www.midishow.com 目前没有公开 JSON API，并且对程序请求会返回 Cloudflare
//! 403；这里使用社区公开的中转服务（它从 midishow.com 曲库抓取搜索结果）。
//! 用户仍可在浏览器中访问 www.midishow.com 查看原始曲目页面。

use std::path::{Path, PathBuf};
#[cfg(not(target_family = "wasm"))]
use std::time::Duration;

#[cfg(not(target_family = "wasm"))]
use reqwest::blocking::Client;
#[cfg(not(target_family = "wasm"))]
use reqwest::header::{ACCEPT, HeaderMap, HeaderValue};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
#[cfg(target_family = "wasm")]
use wasm_bindgen::JsCast;
#[cfg(target_family = "wasm")]
use wasm_bindgen_futures::JsFuture;

pub(crate) const API_BASE: &str = "https://midishow.tdgzs.top";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct OnlineMidi {
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) id: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) title: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) author: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) downloads: u64,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) rating: f64,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) rating_count: u32,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) size: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) duration: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) tracks: u32,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) instruments: u32,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) std: String,
    #[serde(default, deserialize_with = "null_or_default")]
    pub(crate) cached: bool,
}

/// Some MidiShow results carry `null` for numeric or text metadata; treat those
/// fields as their empty default instead of failing the whole result list.
fn null_or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl OnlineMidi {
    pub(crate) fn display_title(&self) -> String {
        if self.title.trim().is_empty() {
            format!("MIDI #{}", self.id)
        } else {
            self.title.clone()
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct SearchOutcome {
    pub(crate) request_id: u64,
    pub(crate) query: String,
    pub(crate) page: usize,
    pub(crate) result: Result<Vec<OnlineMidi>, String>,
}

#[derive(Clone, Debug)]
pub(crate) struct DownloadOutcome {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) playlist_index: usize,
    pub(crate) playlist_name: String,
    pub(crate) result: Result<PathBuf, String>,
}

#[cfg(not(target_family = "wasm"))]
fn client() -> Result<Client, String> {
    let mut headers = HeaderMap::new();
    headers.insert(
        ACCEPT,
        HeaderValue::from_static("application/json, text/plain, */*"),
    );
    Client::builder()
        .user_agent(USER_AGENT)
        .default_headers(headers)
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| format!("无法初始化网络连接：{error}"))
}

#[cfg(not(target_family = "wasm"))]
fn network_error(context: &str, error: reqwest::Error) -> String {
    format!("{context}：{}", short_error(error.to_string()))
}

fn short_error(mut message: String) -> String {
    message = message.replace('\n', " ").replace('\r', " ");
    let message = message.trim();
    if message.chars().count() > 160 {
        format!("{}…", message.chars().take(160).collect::<String>())
    } else {
        message.to_string()
    }
}

fn api_error(status: u16, body: &str) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|value| value.get("error").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| {
            let trimmed = body.trim();
            if trimmed.is_empty() {
                "服务未返回错误信息".to_string()
            } else {
                trimmed.chars().take(160).collect()
            }
        });
    format!("HTTP {status}：{message}")
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn search(query: &str, page: usize) -> Result<Vec<OnlineMidi>, String> {
    let client = client()?;
    let response = client
        .get(format!("{API_BASE}/api/search"))
        .query(&[("q", query), ("page", &page.to_string())])
        .send()
        .map_err(|error| network_error("搜索请求失败", error))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|error| network_error("读取搜索响应失败", error))?;
    if !status.is_success() {
        return Err(api_error(status.as_u16(), &text));
    }
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        format!(
            "MidiShow 搜索返回了无法识别的数据：{}",
            short_error(error.to_string())
        )
    })?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("MidiShow 搜索服务返回失败")
            .to_string());
    }
    let results = value
        .get("results")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let items: Vec<OnlineMidi> = serde_json::from_value(results)
        .map_err(|error| format!("解析搜索结果失败：{}", short_error(error.to_string())))?;
    Ok(items.into_iter().filter(|item| !item.id.is_empty()).collect())
}

#[cfg(not(target_family = "wasm"))]
pub(crate) fn download(item: &OnlineMidi, download_dir: &Path) -> Result<PathBuf, String> {
    let client = client()?;
    let response = client
        .post(format!("{API_BASE}/api/fetch"))
        .json(&serde_json::json!({ "id": item.id }))
        .send()
        .map_err(|error| network_error("获取下载地址失败", error))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|error| network_error("读取下载地址响应失败", error))?;
    if !status.is_success() {
        return Err(api_error(status.as_u16(), &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("下载服务返回了无法识别的数据：{error}"))?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("MidiShow 下载服务返回失败")
            .to_string());
    }
    let raw_url = value
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "下载服务未返回文件地址".to_string())?;
    let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.to_string()
    } else {
        format!("{API_BASE}{raw_url}")
    };
    let response = client
        .get(&url)
        .send()
        .map_err(|error| network_error("下载 MIDI 文件失败", error))?;
    let status = response.status();
    let bytes = response
        .bytes()
        .map_err(|error| network_error("读取 MIDI 文件失败", error))?;
    if !status.is_success() {
        return Err(api_error(status.as_u16(), &String::from_utf8_lossy(&bytes)));
    }
    if !bytes.starts_with(b"MThd") {
        return Err("下载到的文件不是有效的 MIDI（缺少 MThd 文件头）".to_string());
    }
    std::fs::create_dir_all(download_dir)
        .map_err(|error| format!("无法创建下载目录：{error}"))?;
    let path = download_dir.join(safe_file_name(&item.title, &item.id));
    std::fs::write(&path, &bytes).map_err(|error| format!("无法保存下载的 MIDI 文件：{error}"))?;
    Ok(path)
}

#[cfg(target_family = "wasm")]
fn js_error(error: wasm_bindgen::JsValue) -> String {
    if let Ok(error) = error.clone().dyn_into::<js_sys::Error>() {
        let message: String = error.message().into();
        if !message.is_empty() {
            return short_error(message);
        }
    }
    short_error(error.as_string().unwrap_or_else(|| format!("{error:?}")))
}

#[cfg(target_family = "wasm")]
async fn browser_fetch(url: &str) -> Result<web_sys::Response, String> {
    let window = web_sys::window().ok_or_else(|| "浏览器窗口不可用".to_string())?;
    let response = JsFuture::from(window.fetch_with_str(url))
        .await
        .map_err(|error| format!("网络请求失败：{}", js_error(error)))?;
    response
        .dyn_into::<web_sys::Response>()
        .map_err(|_| "网络请求返回了无效响应".to_string())
}

#[cfg(target_family = "wasm")]
async fn browser_response_text(response: &web_sys::Response) -> Result<String, String> {
    let text = JsFuture::from(
        response
            .text()
            .map_err(|error| format!("读取响应失败：{}", js_error(error)))?,
    )
    .await
    .map_err(|error| format!("读取响应失败：{}", js_error(error)))?;
    text.as_string()
        .ok_or_else(|| "服务返回了无法识别的文本响应".to_string())
}

/// Browser-native search using `fetch` (the API sends permissive CORS headers,
/// so this path needs no Caddy reverse-proxy workaround).
#[cfg(target_family = "wasm")]
pub(crate) async fn web_search(query: &str, page: usize) -> Result<Vec<OnlineMidi>, String> {
    let encoded = js_sys::encode_uri_component(query).as_string().unwrap_or_default();
    let url = format!("{API_BASE}/api/search?q={encoded}&page={page}");
    let response = browser_fetch(&url).await?;
    let status = response.status();
    let text = browser_response_text(&response).await?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text).map_err(|error| {
        format!(
            "MidiShow 搜索返回了无法识别的数据：{}",
            short_error(error.to_string())
        )
    })?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("MidiShow 搜索服务返回失败")
            .to_string());
    }
    let results = value
        .get("results")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let items: Vec<OnlineMidi> = serde_json::from_value(results)
        .map_err(|error| format!("解析搜索结果失败：{}", short_error(error.to_string())))?;
    Ok(items.into_iter().filter(|item| !item.id.is_empty()).collect())
}

/// Browser-native download: `/api/fetch` returns a short-lived relative URL,
/// then the file is fetched into WASM memory instead of the local disk. The
/// AppView parses it with `MidiFile::from_bytes` and adds a virtual track path.
#[cfg(target_family = "wasm")]
pub(crate) async fn web_download(item: &OnlineMidi) -> Result<(String, Vec<u8>), String> {
    let window = web_sys::window().ok_or_else(|| "浏览器窗口不可用".to_string())?;
    let options = web_sys::RequestInit::new();
    options.set_method("POST");
    options.set_mode(web_sys::RequestMode::Cors);
    let payload = serde_json::json!({ "id": item.id }).to_string();
    options.set_body(&wasm_bindgen::JsValue::from_str(&payload));
    let request = web_sys::Request::new_with_str_and_init(
        &format!("{API_BASE}/api/fetch"),
        &options,
    )
    .map_err(|error| format!("无法创建下载请求：{}", js_error(error)))?;
    request
        .headers()
        .set("Content-Type", "application/json")
        .map_err(|error| format!("无法设置下载请求头：{}", js_error(error)))?;
    let response = JsFuture::from(window.fetch_with_request(&request))
        .await
        .map_err(|error| format!("获取下载地址失败：{}", js_error(error)))?;
    let response: web_sys::Response = response
        .dyn_into()
        .map_err(|_| "下载服务返回了无效响应".to_string())?;
    let status = response.status();
    let text = browser_response_text(&response).await?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &text));
    }
    let value: Value = serde_json::from_str(&text)
        .map_err(|error| format!("下载服务返回了无法识别的数据：{error}"))?;
    if value.get("ok").and_then(Value::as_bool) == Some(false) {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("MidiShow 下载服务返回失败")
            .to_string());
    }
    let raw_url = value
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| "下载服务未返回文件地址".to_string())?;
    let url = if raw_url.starts_with("http://") || raw_url.starts_with("https://") {
        raw_url.to_string()
    } else {
        format!("{API_BASE}{raw_url}")
    };
    let response = browser_fetch(&url).await?;
    let status = response.status();
    let array = JsFuture::from(
        response
            .array_buffer()
            .map_err(|error| format!("读取 MIDI 文件失败：{}", js_error(error)))?,
    )
    .await
    .map_err(|error| format!("读取 MIDI 文件失败：{}", js_error(error)))?;
    let bytes = js_sys::Uint8Array::new(&array).to_vec();
    if !(200..300).contains(&status) {
        return Err(api_error(status, &String::from_utf8_lossy(&bytes)));
    }
    if !bytes.starts_with(b"MThd") {
        return Err("下载到的文件不是有效的 MIDI（缺少 MThd 文件头）".to_string());
    }
    Ok((safe_file_name(&item.title, &item.id), bytes))
}

/// 判断在线搜索结果是否已经出现在任意播放列表中：
/// 1. 优先匹配本应用下载时附加的 ` [MidiShow ID]` 后缀；
/// 2. 其次比较去扩展名、去标点空白后的标题，兼容手动导入的同名文件。
pub(crate) fn playlist_has_item<'a>(
    mut files: impl Iterator<Item = &'a str>,
    item: &OnlineMidi,
) -> bool {
    files.any(|path| {
        let stem = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        playlist_file_matches(stem, item)
    })
}

/// 判断一个文件名（不含扩展名）是否对应当前在线搜索结果。
/// 带数字编号的文件只按 MidiShow ID 精确匹配；只有无编号的手动导入文件
/// 才允许使用归一化标题作为回退。
pub(crate) fn playlist_file_matches(stem: &str, item: &OnlineMidi) -> bool {
    let wanted = title_key(&item.title);
    let id_suffix = if item.id.trim().is_empty() {
        None
    } else {
        Some(format!(" [{}]", item.id.trim()).to_lowercase())
    };
    let stem_lower = stem.to_lowercase();
    if let Some(suffix) = &id_suffix {
        if stem_lower.ends_with(suffix) {
            return true;
        }
    }
    // 文件带数字编号但编号与当前结果不同，说明是另一首同名曲目；
    // 此时不能回退到标题比较，否则会把不同 MidiShow 曲目误标为已下载。
    if numeric_bracket_suffix(stem).is_some() {
        return false;
    }
    !wanted.is_empty() && title_key(stem) == wanted
}

fn title_key(title: &str) -> String {
    let lower = title.trim().to_lowercase();
    let trimmed = lower
        .strip_suffix(".midi")
        .or_else(|| lower.strip_suffix(".mid"))
        .unwrap_or(&lower);
    trimmed
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

fn numeric_bracket_suffix(stem: &str) -> Option<&str> {
    let stem = stem.trim_end();
    let position = stem.rfind(" [")?;
    let inner = stem[position + 2..].strip_suffix(']')?;
    if !inner.is_empty() && inner.chars().all(|character| character.is_ascii_digit()) {
        Some(inner)
    } else {
        None
    }
}

fn safe_file_name(title: &str, id: &str) -> String {
    let mut name: String = title
        .chars()
        .filter(|character| {
            !character.is_control()
                && !matches!(character, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        })
        .take(60)
        .collect();
    name = name.trim().trim_end_matches('.').trim().to_string();
    if name.is_empty() {
        name = "midishow".to_string();
    }
    format!("{name} [{id}].mid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downloaded_match_never_falls_back_to_title_for_different_ids() {
        let files = [r"D:\Music\我的世界 [131478].mid"];
        let other_id = OnlineMidi {
            id: "159745".into(),
            title: "我的世界".into(),
            ..Default::default()
        };
        // 同名、不同 MidiShow ID：不能把 [131478] 当作 [159745] 的已下载文件。
        assert!(!playlist_has_item(files.iter().copied(), &other_id));

        let same_id = OnlineMidi {
            id: "131478".into(),
            title: "我的世界".into(),
            ..Default::default()
        };
        assert!(playlist_has_item(files.iter().copied(), &same_id));

        // 手动导入且没有编号后缀的文件仍可按归一化标题匹配。
        assert!(playlist_has_item(
            ["D:/Music/我的世界.MID"].into_iter(),
            &other_id
        ));
    }
}
