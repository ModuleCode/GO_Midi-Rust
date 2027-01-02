//! GO_MIDI! 的浅色中性视觉：白底、细灰边框、黑灰主操作色。
//! 状态提示使用低饱和的绿 / 黄 / 红浅色底，UI 控件统一由 GPUI Kit 主题驱动。

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::component::{Icon, IconName, StyledExt as _};
use gpui_kit::*;

pub const BG: u32 = 0xF7F8FA;
pub const SIDEBAR: u32 = 0xF3F4F6;
pub const SURFACE: u32 = 0xFFFFFF;
pub const SURFACE_2: u32 = 0xF3F4F6;
pub const SURFACE_3: u32 = 0xE5E7EB;
pub const BORDER: u32 = 0xD1D5DB;
pub const BORDER_SOFT: u32 = 0xE5E7EB;
pub const TEXT: u32 = 0x111827;
pub const TEXT_SOFT: u32 = 0x374151;
pub const MUTED: u32 = 0x6B7280;
pub const FAINT: u32 = 0x9CA3AF;
// 主操作色：按钮为近黑色（对应 GPUI Component 的 Primary），滑条同为黑灰。
pub const ACCENT: u32 = 0x111827;
pub const ACCENT_HOVER: u32 = 0x374151;
pub const ACCENT_ACTIVE: u32 = 0x030712;
pub const ACCENT_SOFT: u32 = 0xF1F3F5;
pub const MINT: u32 = 0x0F766E;
pub const MINT_DARK: u32 = 0xCCFBF1;
pub const AMBER: u32 = 0x92400E;
pub const AMBER_DARK: u32 = 0xFEF3C7;
pub const ROSE: u32 = 0xB91C1C;
pub const ROSE_DARK: u32 = 0xFEE2E2;
pub const GREEN: u32 = 0x15803D;
pub const GREEN_DARK: u32 = 0xDCFCE7;
pub const BLUE: u32 = 0x0369A1;
pub const BLUE_DARK: u32 = 0xE0F2FE;

/// 所有按钮、下拉框、标签统一使用 8px 圆角；卡片统一 14px。
pub const CONTROL_RADIUS: f32 = 8.0;
pub const CARD_RADIUS: f32 = 14.0;

#[inline]
pub fn col(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn apply_theme(cx: &mut App) {
    Theme::change(ThemeMode::Light, None, cx);
    Theme::update(cx, |theme| {
        #[cfg(not(target_family = "wasm"))]
        {
            theme.font_family = "Microsoft YaHei UI".into();
            theme.mono_font_family = "Consolas".into();
        }
        #[cfg(target_family = "wasm")]
        {
            theme.font_family = "Noto Sans SC Thin".into();
            theme.mono_font_family = "JetBrains Mono".into();
        }
        theme.font_size = px(14.);
        theme.mono_font_size = px(13.);
        // 全界面统一形状语言：控件 / 标签为 8px 圆角矩形，卡片为 14px。
        theme.radius = px(8.);
        theme.radius_lg = px(14.);
        theme.colors.background = col(BG);
        theme.colors.foreground = col(TEXT);
        theme.colors.primary = col(ACCENT);
        theme.colors.primary_foreground = col(0xFFFFFF);
        theme.colors.primary_hover = col(ACCENT_HOVER);
        theme.colors.primary_active = col(ACCENT_ACTIVE);
        theme.colors.secondary = col(SURFACE_2);
        theme.colors.secondary_hover = col(SURFACE_3);
        theme.colors.secondary_active = col(SURFACE_3);
        theme.colors.secondary_foreground = col(TEXT);
        theme.colors.muted = col(SURFACE_2);
        theme.colors.muted_foreground = col(MUTED);
        theme.colors.border = col(BORDER);
        // GPUI Kit 中 theme.input 是输入框和默认按钮的边框色（浅色模式下输入框底色由 background 派生）。
        theme.colors.input = col(BORDER_SOFT);
        theme.colors.ring = col(ACCENT);
        theme.colors.selection = col(ACCENT).opacity(0.14);
        theme.colors.caret = col(ACCENT_HOVER);
        // GPUI Kit Default 按钮样式：白底、浅灰细边框、深灰文字，配合按钮上的 shadow_xs。
        theme.colors.button = col(SURFACE);
        theme.colors.button_hover = col(SURFACE_2);
        theme.colors.button_active = col(SURFACE_3);
        theme.colors.button_foreground = col(TEXT);
        theme.colors.button_primary = col(ACCENT);
        theme.colors.button_primary_hover = col(ACCENT_HOVER);
        theme.colors.button_primary_active = col(ACCENT_ACTIVE);
        theme.colors.button_primary_foreground = col(0xFFFFFF);
        theme.colors.danger = col(0xDC2626);
        theme.colors.danger_hover = col(0xB91C1C);
        theme.colors.danger_active = col(0x991B1B);
        theme.colors.danger_foreground = col(0xFFFFFF);
        theme.colors.success = col(GREEN);
        theme.colors.warning = col(AMBER);
        theme.colors.info = col(BLUE);
        theme.colors.accent = col(ACCENT_SOFT);
        theme.colors.accent_foreground = col(ACCENT_HOVER);
        theme.colors.sidebar = col(SIDEBAR);
        theme.colors.title_bar = col(SURFACE);
        theme.colors.popover = col(SURFACE);
        theme.colors.list = col(SURFACE);
        theme.colors.list_hover = col(SURFACE_2);
        theme.colors.list_active = col(ACCENT_SOFT);
        theme.colors.list_active_border = col(ACCENT);
        theme.colors.tab = col(SURFACE_2);
        theme.colors.tab_active = col(ACCENT_SOFT);
        // 危险操作采用演示页同款的浅红底 + 深红字，而不是整块高饱和红色。
        theme.colors.button_danger = col(ROSE_DARK);
        theme.colors.button_danger_hover = col(0xFECACA);
        theme.colors.button_danger_active = col(0xFCA5A5);
        theme.colors.button_danger_foreground = col(ROSE);
        // GPUI Kit Slider 的主题令牌，使用统一的主色。
        theme.tokens.slider_bar = col(ACCENT).into();
        theme.tokens.slider_thumb = col(ACCENT_HOVER).into();
    });
}

/// 通用卡片容器。
pub fn card() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(col(SURFACE))
        .border_1()
        .border_color(col(BORDER_SOFT))
        .rounded(px(CARD_RADIUS))
}

pub fn pill(text: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> Div {
    div()
        .h_flex()
        .items_center()
        .gap_1()
        .px_2()
        .py(px(3.))
        .rounded(px(CONTROL_RADIUS))
        .bg(bg)
        .text_color(fg)
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .child(text.into())
}

pub fn dot(color: Hsla, size: f32) -> Div {
    div().size(px(size)).rounded_full().bg(color)
}

pub fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

pub fn small_caps(text: impl Into<SharedString>, color: Hsla) -> Div {
    div()
        .text_size(px(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(text.into())
}

/// 统一使用圆角矩形图标按钮；只保留状态圆点作为圆形元素。
pub fn round_button(id: impl Into<ElementId>, icon_name: IconName, size: f32) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(CONTROL_RADIUS))
        .bg(col(SURFACE_2))
        .text_color(col(TEXT_SOFT))
        .cursor_pointer()
        .hover(|style| style.bg(col(SURFACE_3)).text_color(col(TEXT)))
        .child(icon(icon_name, size * 0.45, col(TEXT)))
}

/// 一块带图标的侧边栏按钮。
pub fn icon_label_button(
    id: impl Into<ElementId>,
    icon_name: IconName,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .h_flex()
        .items_center()
        .gap_2()
        .h(px(34.))
        .px_3()
        .rounded(px(CONTROL_RADIUS))
        .bg(col(SURFACE_2))
        .text_color(col(TEXT_SOFT))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(col(SURFACE_3)).text_color(col(TEXT)))
        .child(icon(icon_name, 15., col(TEXT_SOFT)))
        .child(label.into())
}

pub fn truncate(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        text.to_owned()
    } else {
        let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
