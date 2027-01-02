//! SNTP 时间同步（不修改系统时钟，只校准应用内部时间）。
//!
//! 定时播放使用这里的校准时钟；网络不可用时优雅退回系统时间，
//! 并在界面显示“未同步”，不会让播放功能不可用。

use std::net::{ToSocketAddrs, UdpSocket};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use web_time::Instant;

use super::util::unix_now_ms;

const NTP_UNIX_EPOCH_SECONDS: u64 = 2_208_988_800;
const SERVERS: [&str; 4] = [
    "ntp.aliyun.com",
    "ntp.tencent.com",
    "cn.pool.ntp.org",
    "pool.ntp.org",
];

#[derive(Clone, Debug, Default)]
pub struct NtpSnapshot {
    pub synced: bool,
    pub syncing: bool,
    pub offset_ms: f64,
    pub rtt_ms: f64,
    pub last_sync_unix_ms: Option<f64>,
    pub server: String,
    pub last_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NtpSample {
    pub server: String,
    pub offset_ms: f64,
    pub delay_ms: f64,
}

#[derive(Clone, Debug)]
pub struct NtpSyncResult {
    pub offset_ms: f64,
    pub delay_ms: f64,
    pub server: String,
    pub samples: usize,
}

#[derive(Default)]
struct Inner {
    synced: bool,
    syncing: bool,
    offset_ms: f64,
    rtt_ms: f64,
    last_sync_unix_ms: Option<f64>,
    server: String,
    last_error: Option<String>,
}

pub struct NtpClock {
    inner: Mutex<Inner>,
}

impl NtpClock {
    fn new() -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
        }
    }

    pub fn global() -> &'static Self {
        static CLOCK: OnceLock<NtpClock> = OnceLock::new();
        CLOCK.get_or_init(NtpClock::new)
    }

    /// 校准后的当前 Unix 毫秒时间；未同步时等同于系统时间。
    pub fn now_unix_ms(&self) -> f64 {
        let inner = self.inner.lock().unwrap_or_else(|lock| lock.into_inner());
        unix_now_ms() + if inner.synced { inner.offset_ms } else { 0.0 }
    }

    pub fn snapshot(&self) -> NtpSnapshot {
        let inner = self.inner.lock().unwrap_or_else(|lock| lock.into_inner());
        NtpSnapshot {
            synced: inner.synced,
            syncing: inner.syncing,
            offset_ms: inner.offset_ms,
            rtt_ms: inner.rtt_ms,
            last_sync_unix_ms: inner.last_sync_unix_ms,
            server: inner.server.clone(),
            last_error: inner.last_error.clone(),
        }
    }

    pub fn is_synced(&self) -> bool {
        self.inner.lock().unwrap_or_else(|lock| lock.into_inner()).synced
    }

    /// 在后台线程执行一次同步。重复点击是安全的：已有同步在跑时直接返回。
    pub fn sync_in_background(&'static self) {
        #[cfg(target_family = "wasm")]
        {
            self.inner
                .lock()
                .unwrap_or_else(|lock| lock.into_inner())
                .last_error = Some("Web 版暂不支持 NTP 网络校时".to_string());
            return;
        }
        {
            let mut inner = self.inner.lock().unwrap_or_else(|lock| lock.into_inner());
            if inner.syncing {
                return;
            }
            inner.syncing = true;
            inner.last_error = None;
        }
        std::thread::Builder::new()
            .name("go-midi-ntp".into())
            .spawn(move || {
                let result = self.sync_blocking();
                let mut inner = self.inner.lock().unwrap_or_else(|lock| lock.into_inner());
                inner.syncing = false;
                match result {
                    Ok(result) => {
                        inner.synced = true;
                        inner.offset_ms = result.offset_ms;
                        inner.rtt_ms = result.delay_ms;
                        inner.last_sync_unix_ms = Some(unix_now_ms() + result.offset_ms);
                        inner.server = result.server;
                        inner.last_error = None;
                    }
                    Err(error) => {
                        inner.last_error = Some(error);
                    }
                }
            })
            .ok();
    }

    /// 启动自动同步：启动即尝试，此后每 10 分钟校准一次。
    pub fn start_auto_sync(&'static self) {
        #[cfg(target_family = "wasm")]
        {
            return;
        }
        static STARTED: OnceLock<()> = OnceLock::new();
        if STARTED.set(()).is_err() {
            return;
        }
        self.sync_in_background();
        std::thread::Builder::new()
            .name("go-midi-ntp-auto".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_secs(600));
                if self.is_synced() {
                    let _ = self.sync_blocking();
                    // 自动重同步失败时保留上一次成功结果，不显示离线。
                } else {
                    self.sync_in_background();
                }
            })
            .ok();
    }

    fn sync_blocking(&self) -> Result<NtpSyncResult, String> {
        let mut samples: Vec<NtpSample> = Vec::new();
        let mut last_error = String::from("没有可用的 NTP 服务器");
        for server in SERVERS {
            for _ in 0..2 {
                match query_once(server, 650) {
                    Ok(sample) => {
                        samples.push(sample);
                        if samples.len() >= 4 {
                            break;
                        }
                    }
                    Err(error) => last_error = format!("{server}: {error}"),
                }
            }
            if samples.len() >= 4 {
                break;
            }
        }
        if samples.is_empty() {
            return Err(format!("NTP 同步失败：{last_error}"));
        }
        let result = aggregate_samples(&samples);
        Ok(result)
    }
}

pub fn aggregate_samples(samples: &[NtpSample]) -> NtpSyncResult {
    let min_delay = samples
        .iter()
        .map(|sample| sample.delay_ms.max(0.0))
        .fold(f64::INFINITY, f64::min);
    let threshold = (min_delay * 1.5).max(min_delay + 10.0);
    let mut accepted: Vec<&NtpSample> = samples
        .iter()
        .filter(|sample| sample.delay_ms > 0.0 && sample.delay_ms <= threshold)
        .collect();
    if accepted.is_empty() {
        accepted = samples.iter().collect();
    }
    let mut weight_sum = 0.0;
    let mut offset_sum = 0.0;
    let mut delay_sum = 0.0;
    for sample in &accepted {
        let delay = sample.delay_ms.max(0.1);
        let weight = 1.0 / (delay * delay);
        weight_sum += weight;
        offset_sum += sample.offset_ms * weight;
        delay_sum += sample.delay_ms * weight;
    }
    let best = accepted
        .iter()
        .min_by(|a, b| a.delay_ms.total_cmp(&b.delay_ms))
        .copied()
        .unwrap_or(&samples[0]);
    NtpSyncResult {
        offset_ms: offset_sum / weight_sum,
        delay_ms: delay_sum / weight_sum,
        server: best.server.clone(),
        samples: accepted.len(),
    }
}

fn query_once(server: &str, timeout_ms: u64) -> Result<NtpSample, String> {
    let addresses: Vec<_> = (server, 123)
        .to_socket_addrs()
        .map_err(|error| error.to_string())?
        .collect();
    if addresses.is_empty() {
        return Err("无法解析服务器地址".into());
    }
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_millis(timeout_ms)))
        .map_err(|error| error.to_string())?;
    let mut last_error = String::from("连接失败");
    for address in addresses {
        if address.is_ipv6() {
            continue;
        }
        if let Err(error) = socket.connect(address) {
            last_error = error.to_string();
            continue;
        }
        let mut request = [0u8; 48];
        request[0] = 0x1B; // LI=0, VN=3, Mode=3 (client)
        let transmit_unix_ms = unix_now_ms();
        let (secs, frac) = unix_ms_to_ntp(transmit_unix_ms);
        request[40..48].copy_from_slice(&encode_ntp_timestamp(secs, frac));
        let sent_at = Instant::now();
        let t1 = unix_now_ms();
        if let Err(error) = socket.send(&request) {
            last_error = error.to_string();
            continue;
        }
        let mut response = [0u8; 64];
        match socket.recv(&mut response) {
            Ok(length) => {
                let t4 = unix_now_ms();
                let _elapsed = sent_at.elapsed().as_secs_f64() * 1000.0;
                if let Some(sample) = parse_ntp_response(
                    &response[..length],
                    &request[40..48],
                    t1,
                    t4,
                    server,
                ) {
                    return Ok(sample);
                }
                last_error = "响应内容不是有效的 NTP 数据包".into();
            }
            Err(error) => last_error = error.to_string(),
        }
    }
    Err(last_error)
}

fn unix_ms_to_ntp(unix_ms: f64) -> (u32, u32) {
    let seconds = (unix_ms / 1000.0).floor().max(0.0);
    let fraction = (unix_ms / 1000.0 - seconds).clamp(0.0, 1.0);
    (
        (seconds as u64 + NTP_UNIX_EPOCH_SECONDS) as u32,
        (fraction * 4_294_967_296.0) as u32,
    )
}

fn encode_ntp_timestamp(seconds: u32, fraction: u32) -> [u8; 8] {
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&seconds.to_be_bytes());
    out[4..].copy_from_slice(&fraction.to_be_bytes());
    out
}

fn decode_ntp_timestamp(bytes: &[u8]) -> Option<f64> {
    if bytes.len() < 8 {
        return None;
    }
    let seconds = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as i64;
    // NTP 32 位秒在 2036 年回绕；把明显小于 Unix 纪元的值视为回绕后的时间。
    let mut unix_seconds = seconds - NTP_UNIX_EPOCH_SECONDS as i64;
    if unix_seconds < 0 {
        unix_seconds += 1i64 << 32;
    }
    let fraction = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as f64
        / 4_294_967_296.0;
    Some(unix_seconds as f64 * 1000.0 + fraction * 1000.0)
}

/// 纯函数：校验并解析一次 SNTP 响应，便于单元测试。
pub fn parse_ntp_response(
    response: &[u8],
    request_transmit: &[u8],
    client_send_ms: f64,
    client_receive_ms: f64,
    server: &str,
) -> Option<NtpSample> {
    if response.len() < 48 {
        return None;
    }
    let leap = response[0] >> 6;
    let mode = response[0] & 0x07;
    let version = (response[0] >> 3) & 0x07;
    let stratum = response[1];
    if leap == 3 || mode != 4 || !(1..=15).contains(&version) || stratum == 0 || stratum >= 16 {
        return None;
    }
    if request_transmit.len() == 8 && response[24..32] != *request_transmit {
        return None;
    }
    let server_receive_ms = decode_ntp_timestamp(&response[32..40])?;
    let server_transmit_ms = decode_ntp_timestamp(&response[40..48])?;
    if server_transmit_ms <= 0.0 || server_receive_ms <= 0.0 {
        return None;
    }
    let offset_ms =
        ((server_receive_ms - client_send_ms) + (server_transmit_ms - client_receive_ms)) / 2.0;
    let delay_ms =
        (client_receive_ms - client_send_ms) - (server_transmit_ms - server_receive_ms);
    if !offset_ms.is_finite() || !delay_ms.is_finite() || delay_ms < -1.0 || offset_ms.abs() > 86_400_000.0 {
        return None;
    }
    Some(NtpSample {
        server: server.to_owned(),
        offset_ms,
        delay_ms: delay_ms.max(0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: f64 = 1_800_000_000_000.0;

    fn fake_response(receive_ms: f64, transmit_ms: f64, request_tx: &[u8; 8]) -> Vec<u8> {
        let mut packet = vec![0u8; 48];
        packet[0] = 0x24; // LI=0, VN=4, Mode=4 (server)
        packet[1] = 2;
        packet[24..32].copy_from_slice(request_tx);
        let (sec, frac) = unix_ms_to_ntp(receive_ms);
        packet[32..40].copy_from_slice(&encode_ntp_timestamp(sec, frac));
        let (sec, frac) = unix_ms_to_ntp(transmit_ms);
        packet[40..48].copy_from_slice(&encode_ntp_timestamp(sec, frac));
        packet
    }

    #[test]
    fn parses_valid_sntp_packet_and_computes_offset() {
        let request_tx = [1u8; 8];
        let t1 = T0;
        let t4 = T0 + 110.0;
        // 客户端钟慢 250ms；服务器处理 10ms，单程 50ms。
        let t2 = T0 + 50.0 + 250.0;
        let t3 = t2 + 10.0;
        let packet = fake_response(t2, t3, &request_tx);
        let sample = parse_ntp_response(&packet, &request_tx, t1, t4, "test").unwrap();
        assert!((sample.offset_ms - 250.0).abs() < 0.01);
        assert!((sample.delay_ms - 100.0).abs() < 0.01);
    }

    #[test]
    fn rejects_invalid_packets() {
        let request_tx = [1u8; 8];
        let good = fake_response(T0 + 20.0, T0 + 30.0, &request_tx);
        assert!(parse_ntp_response(&good[..20], &request_tx, T0, T0 + 50.0, "x").is_none());
        let mut bad = good.clone();
        bad[1] = 0; // kiss-o'-death / unsynchronised
        assert!(parse_ntp_response(&bad, &request_tx, T0, T0 + 50.0, "x").is_none());
        let mut bad = good.clone();
        bad[0] = 0x23; // mode 3 client
        assert!(parse_ntp_response(&bad, &request_tx, T0, T0 + 50.0, "x").is_none());
        assert!(parse_ntp_response(&good, &[2u8; 8], T0, T0 + 50.0, "x").is_none());
    }

    #[test]
    fn weighted_aggregate_prefers_low_rtt_samples() {
        let samples = vec![
            NtpSample { server: "a".into(), offset_ms: 100.0, delay_ms: 12.0 },
            NtpSample { server: "b".into(), offset_ms: 10.0, delay_ms: 5.0 },
            NtpSample { server: "c".into(), offset_ms: 500.0, delay_ms: 300.0 },
        ];
        let result = aggregate_samples(&samples);
        assert_eq!(result.server, "b");
        assert_eq!(result.samples, 2);
        assert!(result.offset_ms < 30.0);
    }

    #[test]
    fn ntp_timestamp_roundtrip_and_epoch_math() {
        let (sec, frac) = unix_ms_to_ntp(T0 + 123.0);
        let decoded = decode_ntp_timestamp(&encode_ntp_timestamp(sec, frac)).unwrap();
        assert!((decoded - (T0 + 123.0)).abs() < 0.001);
        let mut wrapped = vec![0u8; 8];
        // 2036 年回绕后的 NTP 时间（相当于 2036-02-07 之后）
        let small = 1000u32;
        wrapped[..4].copy_from_slice(&small.to_be_bytes());
        let decoded = decode_ntp_timestamp(&wrapped).unwrap();
        assert!(decoded > 2_000_000_000_000.0);
    }
}
