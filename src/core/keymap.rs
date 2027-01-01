//! 音符 → 物理按键映射。
//!
//! 文本格式与原版兼容，并额外正确处理“鼠标键作为主键”的写法：
//! `q+` 表示 Shift+Q，`c-` 表示 Ctrl+C，`LMB*` 表示 Alt+鼠标左键。

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

use super::util::decode_text_bytes;

pub const MOD_SHIFT: u8 = 1;
pub const MOD_CTRL: u8 = 2;
pub const MOD_ALT: u8 = 4;
pub const MOD_MOUSE_L: u8 = 8;
pub const MOD_MOUSE_M: u8 = 16;
pub const MOD_MOUSE_R: u8 = 32;

/// 鼠标主键使用虚拟键码范围之外的特殊值，由键盘模拟层解释。
pub const VK_MOUSE_L: u16 = 0x1001;
pub const VK_MOUSE_M: u16 = 0x1002;
pub const VK_MOUSE_R: u16 = 0x1003;

pub const KEYMAP_FF14_ID: &str = "builtin:ff14";
pub const KEYMAP_YYS_ID: &str = "builtin:yys";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyMapping {
    pub vk: u16,
    pub modifiers: u8,
}

impl KeyMapping {
    pub fn new(vk: u16, modifiers: u8) -> Self {
        Self { vk, modifiers }
    }

    pub fn is_empty(&self) -> bool {
        self.vk == 0
    }

    pub fn key_string(&self) -> String {
        if self.vk == 0 {
            return String::new();
        }
        let mut text = match self.vk {
            VK_MOUSE_L => "lmb".to_owned(),
            VK_MOUSE_M => "mmb".to_owned(),
            VK_MOUSE_R => "rmb".to_owned(),
            vk => vk_to_name(vk)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("vk:{vk:02x}")),
        };
        if self.modifiers & MOD_SHIFT != 0 {
            text.push('+');
        }
        if self.modifiers & MOD_CTRL != 0 {
            text.push('-');
        }
        if self.modifiers & MOD_ALT != 0 {
            text.push('*');
        }
        if self.modifiers & MOD_MOUSE_L != 0 {
            text.push_str("lmb");
        }
        if self.modifiers & MOD_MOUSE_M != 0 {
            text.push_str("mmb");
        }
        if self.modifiers & MOD_MOUSE_R != 0 {
            text.push_str("rmb");
        }
        text
    }

    pub fn with_modifiers(mut self, modifiers: u8) -> Self {
        self.modifiers = modifiers;
        self
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeyMap {
    mappings: BTreeMap<u8, KeyMapping>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeymapLoadStats {
    pub total_lines: usize,
    pub valid: usize,
    pub skipped: usize,
}

impl KeyMap {
    pub fn ff14() -> Self {
        let mut map = Self::default();
        let entries: &[(u8, &str)] = &[
            (48, "i"),
            (50, "o"),
            (52, "p"),
            (53, "["),
            (55, "]"),
            (57, "\\"),
            (59, "'"),
            (60, "q"),
            (62, "w"),
            (64, "e"),
            (65, "r"),
            (67, "t"),
            (69, "y"),
            (71, "u"),
            (81, "n"),
            (83, "m"),
            (49, "8"),
            (51, "9"),
            (54, "0"),
            (56, "-"),
            (58, "="),
            (61, "2"),
            (63, "3"),
            (66, "5"),
            (68, "6"),
            (70, "7"),
            (80, "h"),
            (82, "j"),
            (72, "z"),
            (73, "s"),
            (74, "x"),
            (75, "d"),
            (76, "c"),
            (77, "v"),
            (78, "g"),
            (79, "b"),
            (84, "/"),
        ];
        for (pitch, key) in entries {
            if let Some(mapping) = parse_key_string(key) {
                map.mappings.insert(*pitch, mapping);
            }
        }
        map
    }

    pub fn yys() -> Self {
        let mut map = Self::default();
        let entries: &[(u8, &str)] = &[
            (48, "z"),
            (49, "z+"),
            (50, "x"),
            (51, "c-"),
            (52, "c"),
            (53, "v"),
            (54, "v+"),
            (55, "b"),
            (56, "b+"),
            (57, "n"),
            (58, "m-"),
            (59, "m"),
            (60, "a"),
            (61, "a+"),
            (62, "s"),
            (63, "d-"),
            (64, "d"),
            (65, "f"),
            (66, "f+"),
            (67, "g"),
            (68, "g+"),
            (69, "h"),
            (70, "j-"),
            (71, "j"),
            (72, "q"),
            (73, "q+"),
            (74, "w"),
            (75, "e-"),
            (76, "e"),
            (77, "r"),
            (78, "r+"),
            (79, "t"),
            (80, "t+"),
            (81, "y"),
            (82, "u-"),
            (83, "u"),
        ];
        for (pitch, key) in entries {
            if let Some(mapping) = parse_key_string(key) {
                map.mappings.insert(*pitch, mapping);
            }
        }
        map
    }

    pub fn get(&self, pitch: u8) -> Option<KeyMapping> {
        self.mappings.get(&pitch).copied().filter(|m| m.vk != 0)
    }

    pub fn mapping(&self, pitch: u8) -> KeyMapping {
        self.get(pitch).unwrap_or_default()
    }

    pub fn insert(&mut self, pitch: u8, mapping: KeyMapping) -> Option<KeyMapping> {
        if mapping.vk == 0 {
            self.mappings.remove(&pitch)
        } else {
            self.mappings.insert(pitch, mapping)
        }
    }

    pub fn remove(&mut self, pitch: u8) {
        self.mappings.remove(&pitch);
    }

    pub fn mappings(&self) -> &BTreeMap<u8, KeyMapping> {
        &self.mappings
    }

    pub fn mappings_mut(&mut self) -> &mut BTreeMap<u8, KeyMapping> {
        &mut self.mappings
    }

    pub fn len(&self) -> usize {
        self.mappings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mappings.is_empty()
    }

    pub fn clear(&mut self) {
        self.mappings.clear();
    }

    /// 从任意编码的文本解析。只有至少存在一条有效映射才算成功。
    pub fn from_text(text: &str) -> std::result::Result<(Self, KeymapLoadStats), String> {
        let mut map = Self::default();
        let mut stats = KeymapLoadStats::default();
        for raw_line in text.lines() {
            let line = raw_line.trim().trim_start_matches('\u{FEFF}');
            if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
                continue;
            }
            stats.total_lines += 1;
            match parse_mapping_line(line) {
                Some((pitch, mapping)) => {
                    map.mappings.insert(pitch, mapping);
                    stats.valid += 1;
                }
                None => stats.skipped += 1,
            }
        }
        if map.mappings.is_empty() {
            Err(format!(
                "没有找到有效的键位映射（共检查 {} 行）",
                stats.total_lines
            ))
        } else {
            Ok((map, stats))
        }
    }

    pub fn load(path: impl AsRef<Path>) -> Result<(Self, KeymapLoadStats)> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)
            .with_context(|| format!("无法读取键位文件：{}", path.display()))?;
        let text = decode_text_bytes(&bytes);
        let (map, stats) = Self::from_text(&text)
            .map_err(|error| anyhow!("{}：{error}", path.display()))?;
        Ok((map, stats))
    }

    pub fn to_compatible_text(&self) -> String {
        let mut out = String::new();
        out.push_str(" ################################################################\n");
        out.push_str(" # MIDI 键位映射配置文件 · GO_MIDI! Rust / GPUI Kit\n");
        out.push_str(" ################################################################\n");
        out.push_str(" #\n");
        out.push_str(" # 每行一条：音符(或音名) 分隔符 按键\n");
        out.push_str(" # 音名示例：C4、C#4、Db4；也支持 MIDI 编号：60\n");
        out.push_str(" # 分隔符：冒号、等号、空格（全角/半角均可）\n");
        out.push_str(" # 修饰后缀：+ = Shift，- = Ctrl，* = Alt，可叠加\n");
        out.push_str(" # 鼠标键：LMB / MMB / RMB；也可与修饰后缀组合，如 LMB*\n");
        out.push_str(" #\n");
        out.push_str(" # 示例：\n");
        out.push_str(" #   60: z\n");
        out.push_str(" #   C4 = x\n");
        out.push_str(" #   音符 62 (D4)：c\n");
        out.push_str(" #   LMB*          (Alt + 鼠标左键)\n");
        out.push_str(" #\n");
        out.push_str(" ################################################################\n\n");
        for (pitch, mapping) in &self.mappings {
            let key = mapping.key_string();
            if key.is_empty() {
                continue;
            }
            out.push_str(&format!(
                " 音符 {} ({}): {}\n",
                pitch,
                note_name(*pitch),
                key
            ));
        }
        out
    }

    /// 与旧版相同：写入 UTF-8 BOM，便于 Windows 记事本与旧版键位编辑器识别。
    pub fn save(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(self.to_compatible_text().as_bytes());
        std::fs::write(path, bytes)
            .with_context(|| format!("无法保存键位文件：{}", path.display()))
    }
}

pub fn note_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(pitch % 12) as usize], pitch as i16 / 12 - 1)
}

pub fn note_short_name(pitch: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!("{}{}", NAMES[(pitch % 12) as usize], pitch as i16 / 12 - 1)
}

pub fn parse_note_name(text: &str) -> Option<u8> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.chars().all(|c| c.is_ascii_digit()) {
        let pitch: i16 = text.parse().ok()?;
        return (0..=127).contains(&pitch).then_some(pitch as u8);
    }
    let mut chars = text.chars();
    let base = chars.next()?.to_ascii_uppercase();
    let base_semitone = match base {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (accidental, octave_text) = if let Some(rest) = rest.strip_prefix('#') {
        (1i16, rest)
    } else if let Some(rest) = rest.strip_prefix('b').or_else(|| rest.strip_prefix('B')) {
        (-1i16, rest)
    } else {
        (0i16, rest.as_str())
    };
    let octave: i16 = octave_text.trim().parse().ok()?;
    let pitch = (octave + 1) * 12 + base_semitone + accidental;
    (0..=127).contains(&pitch).then_some(pitch as u8)
}

pub fn parse_mapping_line(raw: &str) -> Option<(u8, KeyMapping)> {
    let line = normalize_unicode(raw.trim()).trim().to_owned();
    if line.is_empty() {
        return None;
    }
    let (mut left, mut right) = split_note_and_key(&line)?;
    left = left.trim().trim_start_matches("音符").trim().to_owned();
    if let Some(open) = left.find('(') {
        left.truncate(open);
    }
    let pitch = parse_note_name(left.trim())?;
    right = right.trim().to_owned();
    let mapping = parse_key_string(&right)?;
    Some((pitch, mapping))
}

fn normalize_unicode(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '：' => ':',
            '＝' => '=',
            '－' => '-',
            '＋' => '+',
            '　' => ' ',
            '（' => '(',
            '）' => ')',
            '＊' => '*',
            _ => c,
        })
        .collect()
}

fn split_note_and_key(line: &str) -> Option<(String, String)> {
    if let Some((left, right)) = line.split_once(':').or_else(|| line.split_once('=')) {
        return Some((left.to_owned(), right.to_owned()));
    }
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() >= 2 {
        let key = tokens[tokens.len() - 1];
        let left = line[..line.rfind(key).unwrap_or(0)].trim();
        return Some((left.to_owned(), key.to_owned()));
    }
    // 兼容 `C4-a`、`60 q` 等单分隔符写法（音符本身不含连字符）。
    if let Some((left, right)) = line.split_once('-') {
        let left = left.trim();
        if !left.is_empty() && parse_note_name(left).is_some() {
            return Some((left.to_owned(), format!("-{}", right.trim())));
        }
    }
    None
}

pub fn parse_key_string(key_str: &str) -> Option<KeyMapping> {
    let mut text = normalize_unicode(&key_str.to_ascii_lowercase());
    text = text.trim().to_owned();
    if text.is_empty() {
        return None;
    }
    let mut modifiers = 0u8;
    let bytes_len = |text: &str| text.chars().count();
    loop {
        if bytes_len(&text) <= 1 {
            break;
        }
        if bytes_len(&text) > 3 {
            let lower = text.as_str();
            if lower.ends_with("lmb") {
                modifiers |= MOD_MOUSE_L;
                text.truncate(text.len() - 3);
                continue;
            }
            if lower.ends_with("mmb") {
                modifiers |= MOD_MOUSE_M;
                text.truncate(text.len() - 3);
                continue;
            }
            if lower.ends_with("rmb") {
                modifiers |= MOD_MOUSE_R;
                text.truncate(text.len() - 3);
                continue;
            }
        }
        let last = text.chars().last()?;
        match last {
            '+' => {
                modifiers |= MOD_SHIFT;
                text.pop();
            }
            '-' => {
                modifiers |= MOD_CTRL;
                text.pop();
            }
            '*' => {
                modifiers |= MOD_ALT;
                text.pop();
            }
            _ => break,
        }
    }
    let base = text.trim();
    let vk = match base {
        "lmb" => VK_MOUSE_L,
        "mmb" => VK_MOUSE_M,
        "rmb" => VK_MOUSE_R,
        _ => name_to_vk(base)?,
    };
    Some(KeyMapping { vk, modifiers })
}

fn name_to_vk(name: &str) -> Option<u16> {
    let mut chars = name.chars();
    if name.chars().count() == 1 {
        let c = chars.next()?;
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u16);
        }
        if c.is_ascii_digit() {
            return Some(c as u16);
        }
    }
    Some(match name {
        "[" => 0xDB,
        "]" => 0xDD,
        "\\" => 0xDC,
        "'" => 0xDE,
        "-" => 0xBD,
        "=" | "+" => 0xBB,
        "/" => 0xBF,
        "," => 0xBC,
        "." => 0xBE,
        ";" => 0xBA,
        "`" => 0xC0,
        "enter" | "return" => 0x0D,
        "del" | "delete" => 0x2E,
        "insert" | "ins" => 0x2D,
        "space" | "spacebar" => 0x20,
        "tab" => 0x09,
        "esc" | "escape" => 0x1B,
        "backspace" | "back" => 0x08,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "capslock" => 0x14,
        "num0" => 0x60,
        "num1" => 0x61,
        "num2" => 0x62,
        "num3" => 0x63,
        "num4" => 0x64,
        "num5" => 0x65,
        "num6" => 0x66,
        "num7" => 0x67,
        "num8" => 0x68,
        "num9" => 0x69,
        "f1" => 0x70,
        "f2" => 0x71,
        "f3" => 0x72,
        "f4" => 0x73,
        "f5" => 0x74,
        "f6" => 0x75,
        "f7" => 0x76,
        "f8" => 0x77,
        "f9" => 0x78,
        "f10" => 0x79,
        "f11" => 0x7A,
        "f12" => 0x7B,
        _ => return None,
    })
}

fn vk_to_name(vk: u16) -> Option<&'static str> {
    Some(match vk {
        0x41..=0x5A => {
            return match vk {
                0x41 => Some("a"),
                0x42 => Some("b"),
                0x43 => Some("c"),
                0x44 => Some("d"),
                0x45 => Some("e"),
                0x46 => Some("f"),
                0x47 => Some("g"),
                0x48 => Some("h"),
                0x49 => Some("i"),
                0x4A => Some("j"),
                0x4B => Some("k"),
                0x4C => Some("l"),
                0x4D => Some("m"),
                0x4E => Some("n"),
                0x4F => Some("o"),
                0x50 => Some("p"),
                0x51 => Some("q"),
                0x52 => Some("r"),
                0x53 => Some("s"),
                0x54 => Some("t"),
                0x55 => Some("u"),
                0x56 => Some("v"),
                0x57 => Some("w"),
                0x58 => Some("x"),
                0x59 => Some("y"),
                0x5A => Some("z"),
                _ => None,
            };
        }
        0x30..=0x39 => {
            return match vk {
                0x30 => Some("0"),
                0x31 => Some("1"),
                0x32 => Some("2"),
                0x33 => Some("3"),
                0x34 => Some("4"),
                0x35 => Some("5"),
                0x36 => Some("6"),
                0x37 => Some("7"),
                0x38 => Some("8"),
                0x39 => Some("9"),
                _ => None,
            };
        }
        0xDB => "[",
        0xDD => "]",
        0xDC => "\\",
        0xDE => "'",
        0xBD => "-",
        0xBB => "=",
        0xBF => "/",
        0xBC => ",",
        0xBE => ".",
        0xBA => ";",
        0xC0 => "`",
        0x0D => "enter",
        0x2E => "del",
        0x2D => "insert",
        0x20 => "space",
        0x09 => "tab",
        0x1B => "esc",
        0x08 => "backspace",
        0x24 => "home",
        0x23 => "end",
        0x21 => "pgup",
        0x22 => "pgdn",
        0x25 => "left",
        0x26 => "up",
        0x27 => "right",
        0x28 => "down",
        0x14 => "capslock",
        0x60 => "num0",
        0x61 => "num1",
        0x62 => "num2",
        0x63 => "num3",
        0x64 => "num4",
        0x65 => "num5",
        0x66 => "num6",
        0x67 => "num7",
        0x68 => "num8",
        0x69 => "num9",
        0x70 => "f1",
        0x71 => "f2",
        0x72 => "f3",
        0x73 => "f4",
        0x74 => "f5",
        0x75 => "f6",
        0x76 => "f7",
        0x77 => "f8",
        0x78 => "f9",
        0x79 => "f10",
        0x7A => "f11",
        0x7B => "f12",
        _ => return None,
    })
}

pub fn builtin_keymap(id: &str) -> Option<KeyMap> {
    match id {
        KEYMAP_FF14_ID | "builtin_0" => Some(KeyMap::ff14()),
        KEYMAP_YYS_ID | "builtin_1" => Some(KeyMap::yys()),
        _ => None,
    }
}

pub fn builtin_name(id: &str) -> &'static str {
    match id {
        KEYMAP_FF14_ID | "builtin_0" => "FF14 默认键位",
        KEYMAP_YYS_ID | "builtin_1" => "燕云十六声",
        _ => "自定义键位",
    }
}

pub fn validate_key_token(token: &str) -> bool {
    parse_key_string(token).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_roundtrip() {
        assert_eq!(parse_note_name("C4"), Some(60));
        assert_eq!(parse_note_name("c#4"), Some(61));
        assert_eq!(parse_note_name("Db4"), Some(61));
        assert_eq!(parse_note_name("60"), Some(60));
        assert_eq!(note_name(60), "C4");
        assert_eq!(parse_note_name("G9"), Some(127));
        assert_eq!(parse_note_name("G#9"), None);
        assert_eq!(parse_note_name("H4"), None);
    }

    #[test]
    fn key_syntax_matches_legacy_modifiers() {
        let shift_q = parse_key_string("q+").unwrap();
        assert_eq!(shift_q.vk, b'Q' as u16);
        assert_eq!(shift_q.modifiers, MOD_SHIFT);
        let ctrl_shift_q = parse_key_string("q+-").unwrap();
        assert_eq!(ctrl_shift_q.modifiers, MOD_SHIFT | MOD_CTRL);
        assert_eq!(parse_key_string("LMB*").unwrap().vk, VK_MOUSE_L);
        assert_eq!(parse_key_string("LMB*").unwrap().modifiers, MOD_ALT);
        assert_eq!(parse_key_string("a*lmb").unwrap().vk, b'A' as u16);
        assert_eq!(parse_key_string("a*lmb").unwrap().modifiers, MOD_ALT | MOD_MOUSE_L);
    }

    #[test]
    fn builtin_counts_and_roundtrip() {
        let ff14 = KeyMap::ff14();
        assert_eq!(ff14.len(), 37);
        assert_eq!(ff14.get(60).unwrap().vk, b'Q' as u16);
        let yys = KeyMap::yys();
        assert_eq!(yys.len(), 36);
        assert_eq!(yys.get(83).unwrap().vk, b'U' as u16);
        let (parsed, stats) = KeyMap::from_text(&yys.to_compatible_text()).unwrap();
        assert_eq!(stats.skipped, 0);
        assert_eq!(parsed.mappings(), yys.mappings());
    }

    #[test]
    fn parses_documented_formats_and_skips_bad_lines() {
        let text = "# 注释\nC4: a\nD4 = w\n音符 64 (E4)：d\nF4　f\n66 g\nbad line here\n127: LMB*\nC4 = s\n";
        let (map, stats) = KeyMap::from_text(text).unwrap();
        assert_eq!(stats.valid, 7);
        assert_eq!(stats.skipped, 1);
        assert_eq!(map.get(127).unwrap().vk, VK_MOUSE_L);
        assert_eq!(map.get(127).unwrap().modifiers, MOD_ALT);
        // 后写的映射覆盖旧映射（与旧版一致）
        assert_eq!(map.get(60).unwrap().vk, b'S' as u16);
    }

    #[test]
    fn rejects_empty_maps() {
        assert!(KeyMap::from_text("# only comments\nfoo bar\n").is_err());
    }
}
