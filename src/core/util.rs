use encoding_rs::{BIG5, GB18030, SHIFT_JIS, WINDOWS_1252};

/// 尽量无损地解码用户提供的文本文件。
///
/// 顺序：BOM → UTF-8 → UTF-16 → GB18030 → Big5 → Shift-JIS → Windows-1252。
/// 键位文件在旧版本里可能是 GBK、Big5 或 UTF-8 BOM，这里统一转换。
pub fn decode_text_bytes(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], true);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], false);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    for encoding in [GB18030, BIG5, SHIFT_JIS, WINDOWS_1252] {
        let (decoded, _, had_errors) = encoding.decode(bytes);
        if !had_errors && !decoded.contains('\u{FFFD}') {
            return decoded.into_owned();
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|pair| {
            if little_endian {
                u16::from_le_bytes([pair[0], pair[1]])
            } else {
                u16::from_be_bytes([pair[0], pair[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

/// 将秒格式化为 `mm:ss`；超过一小时显示 `h:mm:ss`。
pub fn format_time(seconds: f64) -> String {
    let total = seconds.max(0.0).floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// 格式化高精度位置；用于需要显示毫秒的播放时间。
pub fn format_time_ms(seconds: f64) -> String {
    let total_ms = (seconds.max(0.0) * 1000.0).round() as u64;
    let total_s = total_ms / 1000;
    let ms = total_ms % 1000;
    let h = total_s / 3600;
    let m = (total_s % 3600) / 60;
    let s = total_s % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}.{ms:03}")
    } else {
        format!("{m:02}:{s:02}.{ms:03}")
    }
}

/// 当前 Unix 时间（毫秒）。系统时钟被手动校准时 NTP 模块会接管这一来源。
pub fn unix_now_ms() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64() * 1000.0)
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_bom_and_gbk() {
        assert_eq!(decode_text_bytes(b"\xEF\xBB\xBFC4: a"), "C4: a");
        // “中文”的 GBK 编码
        assert_eq!(decode_text_bytes(&[0xD6, 0xD0, 0xCE, 0xC4]), "中文");
    }

    #[test]
    fn formats_times() {
        assert_eq!(format_time(0.0), "00:00");
        assert_eq!(format_time(125.9), "02:05");
        assert_eq!(format_time(3725.0), "1:02:05");
        assert_eq!(format_time_ms(65.4321), "01:05.432");
    }
}
