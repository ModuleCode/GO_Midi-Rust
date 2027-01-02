//! 单页、面向游戏自动演奏的界面。
//!
//! 布局沿用原版的使用习惯：播放列表在上方，接着是播放控制、进度条、
//! 倍速/音域、可动态添加的通道卡片，以及底部的键位、NTP、定时与状态栏。
//! 所有高频功能都直接可见，不再需要切页寻找。

use super::*;
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::button::{
    Button, ButtonVariants as _, Toggle, ToggleGroup, ToggleVariants as _,
};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::collapsible::Collapsible;
use gpui_kit::component::combobox::Combobox;
use gpui_kit::component::group_box::GroupBox;
use gpui_kit::component::input::{Input, NumberInput};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu, PopupMenuItem};
use gpui_kit::component::slider::Slider;
use gpui_kit::component::stepper::{Stepper, StepperItem};
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::tag::Tag;
use gpui_kit::component::{
    Disableable as _, FocusableExt as _, Icon, IconName, Selectable as _, Sizable as _, Size,
    StyledExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;

use crate::core::keymap::{KEYMAP_FF14_ID, KEYMAP_YYS_ID};
use crate::theme::*;

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_root(window, cx)
    }
}

impl AppView {
    fn render_root(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut root = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(col(BG))
            .text_color(col(TEXT))
            .overflow_hidden()
            .child(self.render_tab_bar(cx));
        match self.active_tab {
            AppTab::Online => root = root.child(self.render_online_tab(window, cx)),
            AppTab::Ai => root = root.child(self.render_ai_tab(window, cx)),
            AppTab::Settings => root = root.child(self.render_settings_tab(window, cx)),
            AppTab::Local => {
                root = root.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_h_0()
                        .gap(px(5.))
                        .px_4()
                        .pt_2()
                        .pb_2()
                        .child(self.render_playlist_panel(window, cx).flex_1().min_h_0())
                        .child(self.render_transport_row(cx))
                        .child(self.render_progress_row(cx))
                        .child(self.render_control_groups(cx))
                        .child(self.render_channels_collapsible(cx)),
                );
            }
        }
        root.child(self.render_status_bar(window, cx))
            .children(self.render_dialog_overlay(window, cx))
            .children(self.render_picker_overlay(window, cx))
    }

    fn render_tab_bar(&self, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let selected = match self.active_tab {
            AppTab::Local => 0,
            AppTab::Online => 1,
            AppTab::Ai => 2,
            AppTab::Settings => 3,
        };
        div()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_4()
            .flex_shrink_0()
            .px_4()
            .pt_2()
            .child(
                TabBar::new("main-tabs")
                    .underline()
                    .with_size(Size::Medium)
                    .selected_index(selected)
                    .child(Tab::new().label("本地内容"))
                    .child(Tab::new().label("联网内容"))
                    .child(Tab::new().label("音频转MIDI"))
                    .child(Tab::new().label("全局设置"))
                    .on_click(move |index, _window, cx| {
                        let active = match *index {
                            1 => AppTab::Online,
                            2 => AppTab::Ai,
                            3 => AppTab::Settings,
                            _ => AppTab::Local,
                        };
                        view.update(cx, |this, cx| {
                            if this.active_tab != active {
                                if this.active_tab == AppTab::Ai && active != AppTab::Ai {
                                    this.stop_ai_preview_playback();
                                }
                                this.active_tab = active;
                                cx.notify();
                            }
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(col(MUTED))
                    .child(match self.active_tab {
                        AppTab::Online => "MidiShow 在线曲库 · 搜索并下载 MIDI",
                        AppTab::Ai => "AI 相关功能与内容",
                        AppTab::Settings => "常用默认值 · 自动保存到本机配置",
                        AppTab::Local => "本地播放列表与演奏控制",
                    }),
            )
    }

    fn render_settings_tab(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let playback = settings_card(
            "播放与演奏",
            "这些默认值会立即应用到当前播放引擎，并写入本机配置。",
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("默认播放模式"))
                .child(
                    ToggleGroup::new("settings-playmode-toggle")
                        .w(px(560.))
                        .with_size(Size::Medium)
                        .outline()
                        .segmented()
                        .single()
                        .child(ai_option_toggle(
                            "settings-playmode-single",
                            "单曲播放",
                            self.config.play_mode == PlayMode::Single,
                        ))
                        .child(ai_option_toggle(
                            "settings-playmode-single-loop",
                            "单曲循环",
                            self.config.play_mode == PlayMode::SingleLoop,
                        ))
                        .child(ai_option_toggle(
                            "settings-playmode-list",
                            "列表播放",
                            self.config.play_mode == PlayMode::List,
                        ))
                        .child(ai_option_toggle(
                            "settings-playmode-list-loop",
                            "列表循环",
                            self.config.play_mode == PlayMode::ListLoop,
                        ))
                        .child(ai_option_toggle(
                            "settings-playmode-random",
                            "随机播放",
                            self.config.play_mode == PlayMode::Random,
                        ))
                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                            if let Some(index) = next.iter().position(|checked| *checked) {
                                if let Some(mode) = PlayMode::ALL.get(index).copied() {
                                    this.set_play_mode(mode, cx);
                                }
                            }
                        })),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("默认播放倍速"))
                .child(
                    ToggleGroup::new("settings-speed-toggle")
                        .w(px(360.))
                        .with_size(Size::Medium)
                        .outline()
                        .segmented()
                        .single()
                        .child(ai_option_toggle(
                            "settings-speed-05",
                            "0.5×",
                            (self.config.speed - 0.5).abs() < 1e-6,
                        ))
                        .child(ai_option_toggle(
                            "settings-speed-10",
                            "1.0×",
                            (self.config.speed - 1.0).abs() < 1e-6,
                        ))
                        .child(ai_option_toggle(
                            "settings-speed-15",
                            "1.5×",
                            (self.config.speed - 1.5).abs() < 1e-6,
                        ))
                        .child(ai_option_toggle(
                            "settings-speed-20",
                            "2.0×",
                            (self.config.speed - 2.0).abs() < 1e-6,
                        ))
                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                            for (speed, selected) in
                                [0.5_f64, 1.0, 1.5, 2.0].into_iter().zip(next.iter())
                            {
                                if *selected {
                                    this.set_speed_preset(speed, cx);
                                    break;
                                }
                            }
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child(format!("当前 {:.1}×", self.config.speed)),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("和弦演奏"))
                .child(
                    Button::new("settings-decompose")
                        .with_size(Size::Medium)
                        .shadow_xs()
                        .label(if self.config.decompose {
                            "关闭和弦分解"
                        } else {
                            "开启和弦分解"
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            let enabled = !this.config.decompose;
                            this.toggle_decompose(enabled, cx)
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child(format!(
                            "当前{} · 开启后同窗音符按音高依次弹出；关闭则同时按下",
                            if self.config.decompose {
                                "已开启"
                            } else {
                                "已关闭"
                            }
                        )),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("延迟补偿"))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("settings-latency-minus")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("−10 ms")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.adjust_latency(-10, window, cx)
                                })),
                        )
                        .child(
                            div()
                                .w(px(76.))
                                .text_align(TextAlign::Center)
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{} ms", self.config.latency_comp_ms)),
                        )
                        .child(
                            Button::new("settings-latency-plus")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("+10 ms")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.adjust_latency(10, window, cx)
                                })),
                        )
                        .child(
                            Button::new("settings-latency-zero")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("清零")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    let current = this.config.latency_comp_ms as i64;
                                    this.adjust_latency(-current, window, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child("仅影响定时播放的提前触发量"),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("目标音域"))
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(settings_small_text("最低"))
                        .child(
                            Button::new("settings-pitch-min-down")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("−")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.adjust_pitch_min(-1, cx)
                                })),
                        )
                        .child(settings_pitch_value(self.config.pitch_min))
                        .child(
                            Button::new("settings-pitch-min-up")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("+")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.adjust_pitch_min(1, cx)
                                })),
                        )
                        .child(div().w(px(12.)))
                        .child(settings_small_text("最高"))
                        .child(
                            Button::new("settings-pitch-max-down")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("−")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.adjust_pitch_max(-1, cx)
                                })),
                        )
                        .child(settings_pitch_value(self.config.pitch_max))
                        .child(
                            Button::new("settings-pitch-max-up")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .label("+")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.adjust_pitch_max(1, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child(format!(
                            "{} ↔ {} · 演奏时只映射此范围内的音符",
                            self.config.pitch_min, self.config.pitch_max
                        )),
                ),
        );

        let ai_defaults = settings_card(
            "AI 音乐转 MIDI 默认值",
            "与「开始转换」步骤的运行设备和模型大小共用同一份配置。",
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("运行设备"))
                .child(
                    ToggleGroup::new("settings-ai-device-toggle")
                        .w(px(208.))
                        .with_size(Size::Medium)
                        .outline()
                        .segmented()
                        .single()
                        .child(ai_option_toggle(
                            "settings-ai-device-cpu",
                            "CPU",
                            self.config.ai_device == AiDevice::Cpu,
                        ))
                        .child(ai_option_toggle(
                            "settings-ai-device-gpu",
                            "GPU",
                            self.config.ai_device == AiDevice::Gpu,
                        ))
                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                            if next.first().copied().unwrap_or(false) {
                                this.set_ai_device(AiDevice::Cpu, cx);
                            } else if next.get(1).copied().unwrap_or(false) {
                                this.set_ai_device(AiDevice::Gpu, cx);
                            }
                        })),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("模型大小"))
                .child(
                    ToggleGroup::new("settings-ai-model-toggle")
                        .w(px(312.))
                        .with_size(Size::Medium)
                        .outline()
                        .segmented()
                        .single()
                        .child(ai_option_toggle(
                            "settings-ai-model-small",
                            "small",
                            self.config.ai_model == AiModelSize::Small,
                        ))
                        .child(ai_option_toggle(
                            "settings-ai-model-medium",
                            "medium",
                            self.config.ai_model == AiModelSize::Medium,
                        ))
                        .child(ai_option_toggle(
                            "settings-ai-model-large",
                            "large",
                            self.config.ai_model == AiModelSize::Large,
                        ))
                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                            if next.first().copied().unwrap_or(false) {
                                this.set_ai_model_size(AiModelSize::Small, cx);
                            } else if next.get(1).copied().unwrap_or(false) {
                                this.set_ai_model_size(AiModelSize::Medium, cx);
                            } else if next.get(2).copied().unwrap_or(false) {
                                this.set_ai_model_size(AiModelSize::Large, cx);
                            }
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child("GPU 使用 CUDA 与 float16；模型越大越占内存"),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("后台内存"))
                .child(
                    Checkbox::new("settings-ai-keep-backend")
                        .with_size(Size::Medium)
                        .checked(self.config.ai_keep_backend_in_memory)
                        .label("转换完成后保留 MuScriptor 后台内存")
                        .on_click(cx.listener(|this, checked: &bool, _, cx| {
                            this.set_ai_keep_backend_in_memory(*checked, cx)
                        })),
                ),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(col(MUTED))
                .child(if self.config.ai_keep_backend_in_memory {
                    "修改会在下一次「开始转换」时自动生效；当前已开启：下次转换会复用同一 Python 后台，转换完成后模型继续驻留；取消勾选会立即释放空闲后台，关闭软件后也会释放。"
                } else {
                    "修改会在下一次「开始转换」时自动生效；当前已关闭：MuScriptor 后台在每次转录完成后自动释放，不会常驻占用内存。"
                }),
        );

        let config_path = self.config_store.path.display().to_string();
        let configuration = settings_card(
            "配置文件与默认值",
            "所有设置自动保存，无需手动应用。",
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_4()
                .child(settings_label("配置文件"))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .text_color(col(MUTED))
                        .child(config_path),
                ),
        )
        .child(
            div()
                .h_flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("settings-open-config")
                        .with_size(Size::Medium)
                        .shadow_xs()
                        .icon(IconName::FolderOpen)
                        .label("打开配置文件夹")
                        .on_click(cx.listener(|this, _, _, cx| this.open_config_folder(cx))),
                )
                .child(
                    Button::new("settings-reset-defaults")
                        .with_size(Size::Medium)
                        .shadow_xs()
                        .label("恢复默认设置")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_settings_to_defaults(window, cx)
                        })),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child("重置上方播放与 AI 默认值；不会清空播放列表、键位映射、窗口尺寸或 MIDI 文件"),
                ),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(col(FAINT))
                .child(format!(
                    "GO_MIDI! · Rust Studio    版本 {}",
                    env!("CARGO_PKG_VERSION")
                )),
        );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .child(
                div()
                    .id("settings-scroll")
                    .w_full()
                    .max_w(px(1000.))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_3()
                    .px_4()
                    .pt_1()
                    .pb_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(col(TEXT))
                                    .child("全局设置"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(col(MUTED))
                                    .child("调整播放与 AI 转录的默认行为。修改会立即保存到本机配置，并在下次启动时继续生效。"),
                            ),
                    )
                    .child(playback)
                    .child(ai_defaults)
                    .child(configuration),
            )
    }

    fn render_ai_tab(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let view = cx.entity();
        let active_step = match &self.ai_transcription {
            AiTranscriptionState::Idle => 0,
            AiTranscriptionState::Selected { .. }
            | AiTranscriptionState::Working { .. }
            | AiTranscriptionState::Failed { .. } => 1,
            AiTranscriptionState::Adjusting { .. } => 2,
            AiTranscriptionState::Ready { .. } => 3,
        };
        let step_label = move |index: usize, label: &'static str| {
            div()
                .text_size(px(12.))
                .font_weight(if index == active_step {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .text_color(col(if index <= active_step {
                    TEXT_SOFT
                } else {
                    MUTED
                }))
                .child(label)
        };
        let status_pill = match &self.ai_transcription {
            AiTranscriptionState::Idle => {
                pill("本地 AI 识别", col(BLUE_DARK), col(BLUE))
            }
            AiTranscriptionState::Selected { .. } => {
                pill("文件已就绪", col(BLUE_DARK), col(BLUE))
            }
            AiTranscriptionState::Working { progress, .. } => pill(
                format!("分析中 {:.0}%", progress.clamp(0.0, 1.0) * 100.0),
                col(AMBER_DARK),
                col(AMBER),
            ),
            AiTranscriptionState::Adjusting { .. } => {
                pill("可调整草稿", col(BLUE_DARK), col(BLUE))
            }
            AiTranscriptionState::Ready { .. } => {
                pill("MIDI 已生成", col(GREEN_DARK), col(GREEN))
            }
            AiTranscriptionState::Failed { .. } => {
                pill("转换失败", col(ROSE_DARK), col(ROSE))
            }
        };
        let mut header_actions = div().h_flex().items_center().gap_2();
        if active_step > 0 {
            header_actions = header_actions.child(
                Button::new("ai-step-back")
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .icon(IconName::ArrowLeft)
                    .label("上一步")
                    .on_click(cx.listener(|this, _, _, cx| this.ai_step_back(cx))),
            );
        }
        if matches!(self.ai_transcription, AiTranscriptionState::Adjusting { .. }) {
            header_actions = header_actions.child(
                Button::new("ai-confirm-adjustments")
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .primary()
                    .icon(IconName::ArrowRight)
                    .label("下一步：选择保存到的列表")
                    .on_click(
                        cx.listener(|this, _, _, cx| this.confirm_ai_adjustments(cx)),
                    ),
            );
        }
        let header_actions = if matches!(
            self.ai_transcription,
            AiTranscriptionState::Working { .. } | AiTranscriptionState::Adjusting { .. }
        ) {
            header_actions
        } else {
            header_actions.child(status_pill)
        };
        let body = match &self.ai_transcription {
            AiTranscriptionState::Idle => div()
                .flex()
                .flex_1()
                .min_h_0()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .rounded(px(CARD_RADIUS))
                .bg(col(SURFACE))
                .border_1()
                .border_color(col(BORDER_SOFT))
                .child(icon(IconName::Bot, 48., col(FAINT)))
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(col(TEXT_SOFT))
                        .child("上传一首歌，生成 MIDI"),
                )
                .child(
                    div()
                        .max_w(px(560.))
                        .text_size(px(12.))
                        .text_color(col(MUTED))
                        .text_align(TextAlign::Center)
                        .child(
                            "选择 MP3、WAV、OGG、FLAC 或 M4A 音频。MuScriptor 本机后台会识别音符与乐器并生成 MIDI 音轨。",
                        ),
                )
                .child(
                    Button::new("ai-upload-song")
                        .with_size(Size::Medium)
                        .shadow_xs()
                        .primary()
                        .icon(IconName::Plus)
                        .label("上传文件")
                        .on_click(
                            cx.listener(|this, _, _, cx| this.start_ai_song_upload(cx)),
                        ),
                )
                .child(
                    div()
                        .max_w(px(580.))
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .text_align(TextAlign::Center)
                        .child(
                            if cfg!(target_family = "wasm") {
                                "音频只发送到本机 MuScriptor 后台（127.0.0.1:8222），不会发送到外网。请先启动 scripts/start-muscriptor.ps1 并完成模型授权。"
                            } else {
                                "音频只发送到本机 MuScriptor 后台。首次使用需按 backend/README.md 完成 Python 环境、模型许可与 HF_TOKEN；之后点击「开始转换」会自动在后台启动 MuScriptor。"
                            },
                        ),
                ),
            AiTranscriptionState::Selected { source_name } => div()
                .flex()
                .flex_1()
                .min_h_0()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .rounded(px(CARD_RADIUS))
                .bg(col(SURFACE))
                .border_1()
                .border_color(col(BORDER_SOFT))
                .child(icon(IconName::FileText, 46., col(BLUE)))
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(col(TEXT_SOFT))
                        .child("文件已上传，准备开始转换"),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(col(TEXT_SOFT))
                        .child(truncate(source_name, 64)),
                )
                .child(
                    div()
                        .max_w(px(540.))
                        .text_size(px(11.))
                        .text_color(col(MUTED))
                        .text_align(TextAlign::Center)
                        .child("确认后点击「开始转换」，MuScriptor 会在本机识别乐器与音符并生成 MIDI 音轨；需要时会自动启动后台。"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .mt(px(2.))
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(68.))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(col(MUTED))
                                        .child("运行设备"),
                                )
                                .child(
                                    ToggleGroup::new("ai-device-toggle")
                                        .w(px(208.))
                                        .with_size(Size::Medium)
                                        .outline()
                                        .segmented()
                                        .single()
                                        .child(
                                            ai_option_toggle(
                                                "ai-device-cpu",
                                                "CPU",
                                                self.config.ai_device == AiDevice::Cpu,
                                            ),
                                        )
                                        .child(
                                            ai_option_toggle(
                                                "ai-device-gpu",
                                                "GPU",
                                                self.config.ai_device == AiDevice::Gpu,
                                            ),
                                        )
                                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                                            if next.first().copied().unwrap_or(false) {
                                                this.set_ai_device(AiDevice::Cpu, cx);
                                            } else if next.get(1).copied().unwrap_or(false) {
                                                this.set_ai_device(AiDevice::Gpu, cx);
                                            }
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .h_flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .w(px(68.))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(col(MUTED))
                                        .child("模型大小"),
                                )
                                .child(
                                    ToggleGroup::new("ai-model-toggle")
                                        .w(px(312.))
                                        .with_size(Size::Medium)
                                        .outline()
                                        .segmented()
                                        .single()
                                        .child(
                                            ai_option_toggle(
                                                "ai-model-small",
                                                "small",
                                                self.config.ai_model == AiModelSize::Small,
                                            ),
                                        )
                                        .child(
                                            ai_option_toggle(
                                                "ai-model-medium",
                                                "medium",
                                                self.config.ai_model == AiModelSize::Medium,
                                            ),
                                        )
                                        .child(
                                            ai_option_toggle(
                                                "ai-model-large",
                                                "large",
                                                self.config.ai_model == AiModelSize::Large,
                                            ),
                                        )
                                        .on_click(cx.listener(|this, next: &Vec<bool>, _, cx| {
                                            if next.first().copied().unwrap_or(false) {
                                                this.set_ai_model_size(AiModelSize::Small, cx);
                                            } else if next.get(1).copied().unwrap_or(false) {
                                                this.set_ai_model_size(AiModelSize::Medium, cx);
                                            } else if next.get(2).copied().unwrap_or(false) {
                                                this.set_ai_model_size(AiModelSize::Large, cx);
                                            }
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .max_w(px(620.))
                                .text_size(px(10.5))
                                .text_color(col(FAINT))
                                .text_align(TextAlign::Center)
                                .child("选择会保存到配置；切换设备或模型后，下次「开始转换」会自动重启 MuScriptor 后台。GPU 使用 CUDA 版 PyTorch 并以 float16 加载。"),
                        ),
                )
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("ai-start-conversion")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .primary()
                                .icon(IconName::Play)
                                .label("开始转换")
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.start_ai_conversion(cx)),
                                ),
                        )
                ),
            AiTranscriptionState::Working {
                source_name,
                stage,
                progress,
            } => {
                let progress = progress.clamp(0.0, 1.0);
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .rounded(px(CARD_RADIUS))
                    .bg(col(SURFACE))
                    .border_1()
                    .border_color(col(BORDER_SOFT))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT_SOFT))
                            .child("正在转换 MIDI…"),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(col(MUTED))
                            .child(truncate(source_name, 64)),
                    )
                    .child(
                        div()
                            .w(px(460.))
                            .h(px(8.))
                            .rounded_full()
                            .bg(col(SURFACE_3))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(px(460. * progress))
                                    .rounded_full()
                                    .bg(col(ACCENT)),
                            ),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .text_size(px(11.))
                            .text_color(col(MUTED))
                            .child(stage.clone())
                            .child(format!("{:.0}%", progress * 100.0)),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(FAINT))
                            .child(if cfg!(target_family = "wasm") {
                                "MuScriptor 正在本机后台识别，请保持页面打开…"
                            } else {
                                "MuScriptor 正在本机后台识别，完成后可选择要放入的播放列表…"
                            }),
                    )
            }
            AiTranscriptionState::Adjusting { .. } => {
                self.render_ai_adjustment_panel(cx)
            }
            AiTranscriptionState::Ready {
                source_name,
                midi_name,
                note_count,
                duration,
                added_to,
                ..
            } => {
                let playlist_choices: Vec<(usize, String, usize)> = self
                    .config
                    .playlists
                    .iter()
                    .enumerate()
                    .map(|(index, playlist)| {
                        (index, playlist.name.clone(), playlist.files.len())
                    })
                    .collect();
                let current_playlist = self.config.current_playlist;
                let menu_view = view.clone();
                let save_button = Button::new("ai-save-to-playlist")
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .primary()
                    .icon(IconName::FolderOpen)
                    .label("选择播放列表")
                    .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _window, _cx| {
                        let mut menu = menu
                            .min_w(px(220.))
                            .max_w(px(360.))
                            .label("把 MIDI 放到哪个列表？")
                            .separator();
                        for (index, playlist_name, count) in &playlist_choices {
                            let view = menu_view.clone();
                            let target = *index;
                            menu = menu.item(
                                PopupMenuItem::new(format!("{}  ·  {} 首", playlist_name, count))
                                    .checked(target == current_playlist)
                                    .on_click(move |_, _, cx| {
                                        view.update(cx, |this, cx| {
                                            this.add_ai_generated_to_playlist(target, cx);
                                        });
                                    }),
                            );
                        }
                        menu
                    });
                let rename_button = Button::new("ai-rename-midi")
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .icon(IconName::FileText)
                    .label("重命名 MIDI 文件")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_rename_ai_midi_dialog(window, cx)
                    }));
                let added_notice = if let Some(playlist_name) = added_to {
                    div()
                        .h_flex()
                        .items_center()
                        .gap_1()
                        .text_size(px(11.))
                        .text_color(col(GREEN))
                        .child(icon(IconName::CircleCheck, 14., col(GREEN)))
                        .child(format!("已加入「{playlist_name}」"))
                } else {
                    div()
                        .text_size(px(10.5))
                        .text_color(col(FAINT))
                        .child("选择当前列表会立即载入曲目；选择其它列表则只加入该列表。")
                };
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .rounded(px(CARD_RADIUS))
                    .bg(col(SURFACE))
                    .border_1()
                    .border_color(col(BORDER_SOFT))
                    .child(icon(IconName::FileText, 46., col(GREEN)))
                    .child(
                        div()
                            .text_size(px(18.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT_SOFT))
                            .child("MIDI 已生成，选择保存到的列表"),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(col(TEXT_SOFT))
                                    .child(truncate(midi_name, 64)),
                            )
                            .child(pill(
                                format!("{note_count} 个音符"),
                                col(BLUE_DARK),
                                col(BLUE),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(col(MUTED))
                            .child(format!(
                                "来源：{}  ·  时长 {}",
                                truncate(source_name, 44),
                                format_time(*duration)
                            )),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .child(save_button)
                            .child(rename_button),
                    )
                    .child(added_notice)
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(MUTED))
                            .child(if cfg!(target_family = "wasm") {
                                "MIDI 暂存在页面内存中，刷新后清空。"
                            } else {
                                "MIDI 已保存到 midishow 文件夹。"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(FAINT))
                            .text_align(TextAlign::Center)
                            .child("由 MuScriptor 在本机进行多乐器识别，可能生成一个或多个乐器音轨。音频仅发送到本机后台；结果是实验性转录，可能包含识别误差。"),
                    )
                    .child(
                        Button::new("ai-upload-another")
                            .with_size(Size::Medium)
                            .shadow_xs()
                            .icon(IconName::Plus)
                            .label("换一首")
                            .on_click(
                                cx.listener(|this, _, _, cx| this.start_ai_song_upload(cx)),
                            ),
                    )
            }
            AiTranscriptionState::Failed {
                source_name,
                message,
            } => div()
                .flex()
                .flex_1()
                .min_h_0()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .rounded(px(CARD_RADIUS))
                .bg(col(SURFACE))
                .border_1()
                .border_color(col(BORDER_SOFT))
                .child(icon(IconName::TriangleAlert, 42., col(ROSE)))
                .child(
                    div()
                        .text_size(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(col(TEXT_SOFT))
                        .child("生成 MIDI 失败"),
                )
                .when_some(source_name.clone(), |this, source| {
                    this.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(col(MUTED))
                            .child(truncate(&source, 64)),
                    )
                })
                .child(
                    div()
                        .max_w(px(620.))
                        .text_size(px(11.5))
                        .text_color(col(MUTED))
                        .text_align(TextAlign::Center)
                        .child(message.clone()),
                )
                .child(
                    div()
                        .h_flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("ai-conversion-retry")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .primary()
                                .icon(IconName::Play)
                                .label("重新开始转换")
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.start_ai_conversion(cx)),
                                ),
                        )
                        .child(
                            Button::new("ai-upload-retry")
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .icon(IconName::Plus)
                                .label("重新选择文件")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_ai_song_upload(cx)
                                })),
                        ),
                ),
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .px_4()
            .pt_2()
            .pb_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(col(TEXT_SOFT))
                                    .child("AI 音乐转 MIDI"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(col(MUTED))
                                    .child("把歌曲转换成 MIDI 并保存到播放列表"),
                            ),
                    )
                    .child(header_actions),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .justify_center()
                    .flex_shrink_0()
                    .child(
                        Stepper::new("ai-transcription-stepper")
                            .selected_index(active_step)
                            .text_center(true)
                            .w_full()
                            .max_w(px(900.))
                            .items([
                                StepperItem::new().child(step_label(0, "上传文件")),
                                StepperItem::new().child(step_label(1, "开始转换")),
                                StepperItem::new().child(step_label(2, "修改与调整")),
                                StepperItem::new().child(step_label(3, "选择保存到的列表")),
                            ]),
                    ),
            )
            .child(body)
    }

    fn render_online_tab(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let count = self.online_results.len();
        let status_text = if self.online_searching {
            format!("正在搜索「{}」…", self.online_query)
        } else if let Some(error) = &self.online_error {
            error.clone()
        } else if self.online_query.is_empty() {
            "输入关键词，搜索 MidiShow 在线曲库".to_string()
        } else {
            format!(
                "「{}」 · 第 {} 页 · {} 条结果",
                self.online_query, self.online_page, count
            )
        };
        let status_color = if self.online_error.is_some() {
            col(ROSE)
        } else {
            col(MUTED)
        };
        let can_prev = self.online_page > 1 && !self.online_searching;
        let can_next = !self.online_searching && count >= 20;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .px_4()
            .pt_2()
            .pb_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.online_search_input)
                                .with_size(Size::Medium)
                                .shadow_xs()
                                .w_full()
                                .prefix(icon(IconName::Search, 14., col(MUTED))),
                        ),
                    )
                    .child(
                        Button::new("online-search")
                            .with_size(Size::Medium)
                            .shadow_xs()
                            .primary()
                            .icon(IconName::Search)
                            .label(if self.online_searching { "搜索中…" } else { "搜索" })
                            .disabled(self.online_searching)
                            .on_click(cx.listener(|this, _, _, cx| this.start_online_search(cx))),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .text_size(px(11.))
                            .text_color(status_color)
                            .child(truncate(&status_text, 96)),
                    )
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_1()
                            .flex_shrink_0()
                            .child(
                                Button::new("online-prev")
                                    .with_size(Size::Medium)
                                    .shadow_xs()
                                    .icon(IconName::ChevronLeft)
                                    .label("上一页")
                                    .disabled(!can_prev)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let page = this.online_page.saturating_sub(1);
                                        this.search_online_page(page, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(22.))
                                    .text_align(TextAlign::Center)
                                    .text_size(px(10.5))
                                    .text_color(col(MUTED))
                                    .child(self.online_page.to_string()),
                            )
                            .child(
                                Button::new("online-next")
                                    .with_size(Size::Medium)
                                    .shadow_xs()
                                    .icon(IconName::ChevronRight)
                                    .label("下一页")
                                    .disabled(!can_next)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.search_online_page(this.online_page + 1, cx);
                                    })),
                            ),
                    ),
            )
            .child(self.render_online_results(cx))
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(px(10.))
                    .text_color(col(MUTED))
                    .child("数据来源：midishow.com 曲库 · 搜索/下载经社区公开中转 API（每日额度以服务端为准）"),
            )
    }

    fn render_online_results(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let mut list = div()
            .id("online-results")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .rounded(px(CARD_RADIUS))
            .bg(col(SURFACE))
            .border_1()
            .border_color(col(BORDER_SOFT));
        if self.online_searching {
            return list.child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(icon(IconName::Search, 30., col(FAINT)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(col(TEXT_SOFT))
                            .child("正在搜索 MidiShow 在线曲库…"),
                    ),
            );
        }
        if let Some(error) = &self.online_error {
            return list.child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .px_6()
                    .child(icon(IconName::Globe, 30., col(ROSE)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT_SOFT))
                            .child("搜索失败"),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(col(MUTED))
                            .text_align(TextAlign::Center)
                            .child(error.clone()),
                    ),
            );
        }
        if self.online_results.is_empty() {
            let (title, description) = if self.online_query.is_empty() {
                (
                    "搜索 MidiShow 在线曲库",
                    "输入曲名、作者或关键词后点击搜索，即可浏览并下载在线 MIDI。",
                )
            } else {
                (
                    "没有找到相关 MIDI",
                    "可以尝试更短的关键词，或换一个曲名 / 作者名再搜索。",
                )
            };
            return list.child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .px_6()
                    .child(icon(IconName::Globe, 34., col(FAINT)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT_SOFT))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(col(MUTED))
                            .text_align(TextAlign::Center)
                            .child(description),
                    ),
            );
        }
        list.children(
            self.online_results
                .iter()
                .enumerate()
                .map(|(index, item)| self.render_online_result_row(index, item, cx)),
        )
    }

    fn render_online_result_row(
        &self,
        index: usize,
        item: &OnlineMidi,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let author = if item.author.trim().is_empty() {
            "未知作者"
        } else {
            item.author.as_str()
        };
        let duration = if item.duration.trim().is_empty() {
            "?"
        } else {
            item.duration.as_str()
        };
        let size = if item.size.trim().is_empty() {
            String::new()
        } else {
            format!(" · {}", item.size)
        };
        let meta = format!(
            "{} · {} · {} 次下载 · {} 轨{}",
            author, duration, item.downloads, item.tracks, size
        );
        let downloading = self.online_downloading_id.as_deref() == Some(item.id.as_str());
        let downloaded = self.find_online_item_location(item).is_some();
        let view = cx.entity();
        let playlist_choices: Vec<(usize, String, usize)> = self
            .config
            .playlists
            .iter()
            .enumerate()
            .map(|(playlist_index, playlist)| {
                (playlist_index, playlist.name.clone(), playlist.files.len())
            })
            .collect();
        let current_playlist = self.config.current_playlist;
        let menu_item = item.clone();
        div()
            .id(("online-result", index))
            .h_flex()
            .items_center()
            .gap_3()
            .px_3()
            .min_h(px(56.))
            .border_b_1()
            .border_color(col(BORDER_SOFT))
            .child(
                div()
                    .w(px(24.))
                    .flex_shrink_0()
                    .text_size(px(10.5))
                    .text_color(col(FAINT))
                    .child(format!("{:02}", index + 1)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT))
                            .child(item.display_title()),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(10.5))
                            .text_color(col(MUTED))
                            .child(meta),
                    ),
            )
            .child(if downloaded {
                let jump_item = item.clone();
                Button::new(("online-downloaded", index))
                    .with_size(Size::Medium)
                    .icon(IconName::Check)
                    .label("已下载")
                    .tooltip("点击跳到所在播放列表并选中这首曲目")
                    .bg(col(0xD3F3DF))
                    .border_color(col(0xD3F3DF))
                    .text_color(col(MINT))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.jump_to_downloaded_track(&jump_item, window, cx);
                    }))
                    .into_any_element()
            } else {
                Button::new(("online-download", index))
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .icon(IconName::ArrowDown)
                    .label(if downloading { "下载中…" } else { "下载" })
                    .disabled(self.online_downloading_id.is_some())
                    .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _window, _cx| {
                        let mut menu = menu
                            .min_w(px(220.))
                            .max_w(px(360.))
                            .label("下载到播放列表")
                            .separator();
                        for (playlist_index, playlist_name, count) in &playlist_choices {
                            let view = view.clone();
                            let item = menu_item.clone();
                            let target = *playlist_index;
                            menu = menu.item(
                                PopupMenuItem::new(format!("{}  ·  {} 首", playlist_name, count))
                                    .checked(target == current_playlist)
                                    .on_click(move |_, _, cx| {
                                        view.update(cx, |this, cx| {
                                            this.start_online_download(&item, target, cx);
                                        });
                                    }),
                            );
                        }
                        menu
                    })
                    .into_any_element()
            })
    }

    // ───────────────────────── 播放列表 ─────────────────────────

    fn render_playlist_panel(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let current = self.config.current_playlist;
        let playlist = self.config.playlists.get(current);
        let files = playlist
            .map(|playlist| playlist.files.clone())
            .unwrap_or_default();
        let query = self.search_query.trim().to_lowercase();
        let filtered: Vec<(usize, String)> = files
            .iter()
            .enumerate()
            .filter(|(_, path)| {
                query.is_empty()
                    || path.to_lowercase().contains(&query)
                    || file_stem(path).to_lowercase().contains(&query)
            })
            .map(|(index, path)| (index, path.clone()))
            .collect();
        let can_remove = self
            .selected_track
            .is_some_and(|index| index < files.len());
        let _ = window;

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(4.))
            // 第 1 行：播放列表选择 + 新建 / 删除 / 重命名
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Combobox::new(&self.playlist_combo)
                                    .with_size(Size::Medium)
                                    .w_full()
                                    .placeholder("选择播放列表")
                                    .search_placeholder("搜索播放列表…")
                                    .menu_width(px(380.))
                                    .menu_max_h(px(260.))
                                    .render_trigger(|trigger, _window, _cx| {
                                        let selected = trigger
                                            .selection()
                                            .first()
                                            .map(|(_, item)| (item.title.clone(), item.count));
                                        match selected {
                                            Some((title, count)) => div()
                                                .h_flex()
                                                .items_center()
                                                .gap_2()
                                                .min_w_0()
                                                .child(icon(IconName::FolderOpen, 15., col(MUTED)))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .truncate()
                                                        .child(format!(
                                                            "{}   ·   {} 首",
                                                            truncate(&title.to_string(), 30),
                                                            count
                                                        )),
                                                )
                                                .into_any_element(),
                                            None => div()
                                                .text_color(col(MUTED))
                                                .child("选择播放列表")
                                                .into_any_element(),
                                        }
                                    }),
                            ),
                    )
                    .child(
                        Button::new("playlist-new")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::Plus)
                            .label("新建")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_playlist_dialog(window, cx)
                            })),
                    )
                    .child(
                        Button::new("playlist-delete")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(gpui_kit::assets::IconName::Trash)
                            .label("删除")
                            .on_click(cx.listener(|this, _, _, cx| {
                                let index = this.config.current_playlist;
                                this.open_confirm_dialog(DialogKind::DeletePlaylist(index), cx)
                            })),
                    )
                    .child(
                        Button::new("playlist-rename")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::FileText)
                            .label("重命名")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_rename_dialog(window, cx)
                            })),
                    ),
            )
            // 第 2 行：导入 / 移除选中 / 清空 + 搜索
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .h(px(32.))
                    .flex_shrink_0()
                    .child(
                        Button::new("import-midi")
                            .primary()
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::Plus)
                            .label("导入文件")
                            .on_click(cx.listener(|this, _, _, cx| this.import_midi_files(cx))),
                    )
                    .child(
                        Button::new("remove-selected")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::Minus)
                            .label("移除选中")
                            .disabled(!can_remove)
                            .on_click(cx.listener(|this, _, _, cx| this.remove_selected_track(cx))),
                    )
                    .child(
                        Button::new("clear-list")
                            .with_size(Size::Medium).shadow_xs()
                            .label("清空列表")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_confirm_dialog(DialogKind::ClearPlaylist, cx)
                            })),
                    )
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.search_input)
                                .with_size(Size::Medium).shadow_xs()
                                .prefix(icon(IconName::Search, 14., col(MUTED))),
                        ),
                    ),
            )
            // 曲目列表
            .child(
                card()
                    .flex_1()
                    .min_h(px(92.))
                    .p_0()
                    .overflow_hidden()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .justify_between()
                            .h(px(27.))
                            .flex_shrink_0()
                            .px_4()
                            .border_b_1()
                            .border_color(col(BORDER_SOFT))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap_2()
                                    .child(small_caps("曲目列表", col(MUTED)))
                                    .children(
                                        (!query.is_empty()).then(|| {
                                            pill(
                                                format!("{} / {} 首", filtered.len(), files.len()),
                                                col(ACCENT_SOFT),
                                                col(ACCENT_HOVER),
                                            )
                                        }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(col(FAINT))
                                    .child("拖拽把手排序  ·  单击载入  ·  ▶ 立即播放"),
                            ),
                    )
                    .child(if files.is_empty() {
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(icon(IconName::FolderOpen, 30., col(FAINT)))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("播放列表还是空的"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(col(MUTED))
                                    .child("导入 .mid / .midi 文件，开始自动弹琴。"),
                            )
                            .child(
                                Button::new("empty-import")
                                    .primary()
                                    .with_size(Size::Medium).shadow_xs()
                                    .icon(IconName::Plus)
                                    .label("导入 MIDI 文件")
                                    .on_click(cx.listener(|this, _, _, cx| this.import_midi_files(cx))),
                            )
                            .into_any_element()
                    } else if filtered.is_empty() {
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .items_center()
                            .justify_center()
                            .gap_2()
                            .child(icon(IconName::Search, 28., col(FAINT)))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("没有匹配的曲目"),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(col(MUTED))
                                    .child("试试更短的关键词，或清空搜索框。"),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .id("track-list")
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_h_0()
                            .gap(px(3.))
                            .p_2()
                            .overflow_y_scroll()
                            .track_scroll(&self.track_scroll)
                            .children(filtered.iter().map(|(index, path)| {
                                self.render_track_row(*index, path, cx)
                            }))
                            .into_any_element()
                    }),
            )
    }

    fn render_track_row(&self, index: usize, path: &str, cx: &mut Context<Self>) -> AnyElement {
        let menu_view = cx.entity();
        let title = file_stem(path);
        let (track_number, stripped_title) = split_playlist_number(&title);
        let display_title = if stripped_title.is_empty() {
            title.as_str()
        } else {
            stripped_title
        };
        let parent = Path::new(path)
            .parent()
            .map(|parent| parent.display().to_string())
            .unwrap_or_default();
        let detail = match self.midi_cache.get(path) {
            Some(midi) => format!(
                "{} · {} 音符 · {} 音轨",
                format_time(midi.length),
                midi.total_notes,
                midi.tracks.len()
            ),
            None => "MIDI 曲目".to_string(),
        };
        let selected = self.selected_track == Some(index);
        let is_loaded = self.loaded_path.as_deref() == Some(path);
        let is_playing = is_loaded && self.snapshot.status == EngineStatus::Playing;
        let subtitle = format!("{}   ·   {}", truncate(&parent, 56), detail);
        let drag_payload = TrackDrag {
            from: index,
            title: truncate(display_title, 30),
            subtitle: format!("移动到第 {} 位", index + 1),
        };
        div()
            .id(("track-row", index))
            .h_flex()
            .items_center()
            .gap_2()
            .h(px(44.))
            .px_2()
            .rounded(px(8.))
            .bg(if selected { col(ACCENT_SOFT).opacity(0.8) } else { col(SURFACE) })
            .border_1()
            .border_color(if selected { col(ACCENT).opacity(0.58) } else { col(BORDER_SOFT) })
            .hover(|style| style.bg(col(SURFACE_2)))
            .drag_over::<TrackDrag>(|style, _, _, _| style.bg(col(ACCENT_SOFT)))
            .on_drop(cx.listener(move |this, drag: &TrackDrag, _, cx| {
                this.reorder_track(drag.from, index, cx)
            }))
            .child(
                div()
                    .id(("track-drag", index))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(20.))
                    .rounded(px(CONTROL_RADIUS))
                    .text_color(col(FAINT))
                    .cursor_pointer()
                    .hover(|style| style.bg(col(SURFACE_3)).text_color(col(TEXT)))
                    .on_drag(drag_payload, |drag, _, _, cx| cx.new(|_| drag.clone()))
                    .child(icon(IconName::EllipsisVertical, 14., col(MUTED))),
            )
            .child(
                div()
                    .w(px(24.))
                    .text_size(px(10.5))
                    .text_color(col(FAINT))
                    .child(format!("{:02}", index + 1)),
            )
            .child(
                Button::new(("track-select", index))
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .h(px(40.))
                    .justify_start()
                    .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                        if event.click_count() >= 2 {
                            this.restart_track_row(index, cx);
                        } else {
                            this.click_track_row(index, cx);
                        }
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .items_start()
                            .gap(px(1.))
                            .child(
                                div()
                                    .h_flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .w_full()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(truncate(display_title, 60)),
                                    )
                                    .children(track_number.map(|number| {
                                        Tag::custom(
                                            col(0xEFF6FF),
                                            col(BLUE),
                                            col(0xEFF6FF),
                                        )
                                        .with_size(Size::Small)
                                        .rounded(px(6.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .flex_shrink_0()
                                        .child(number.to_string())
                                        .into_any_element()
                                    }))
                                    .children(
                                        self.config
                                            .ai_generated_files
                                            .iter()
                                            .any(|marked| marked == path)
                                            .then(|| {
                                                Tag::custom(
                                                    col(GREEN_DARK),
                                                    col(GREEN),
                                                    col(GREEN_DARK),
                                                )
                                                .with_size(Size::Small)
                                                .rounded(px(6.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .flex_shrink_0()
                                                .child("AI转换")
                                                .into_any_element()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(col(MUTED))
                                    .child(subtitle),
                            ),
                    ),
            )
            .children(is_loaded.then(|| {
                pill(
                    if is_playing { "播放中" } else { "已载入" },
                    if is_playing { col(MINT_DARK) } else { col(ACCENT_SOFT) },
                    if is_playing { col(MINT) } else { col(ACCENT_HOVER) },
                )
                .into_any_element()
            }))
            .child(
                round_button(
                    ("track-play", index),
                    if is_playing { IconName::Pause } else { IconName::Play },
                    28.,
                )
                .tooltip(if is_playing { "暂停" } else { "播放" })
                .on_click(cx.listener(move |this, _, _, cx| this.play_track_row(index, cx))),
            )
            .child(
                round_button(("track-remove", index), gpui_kit::assets::IconName::Trash, 28.)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_track(index, cx))),
            )
            .context_menu(move |menu, _window, _cx| {
                let rename_view = menu_view.clone();
                let delete_view = menu_view.clone();
                menu.item(
                    PopupMenuItem::new("重命名")
                        .icon(IconName::FileText)
                        .on_click(move |_, window, cx| {
                            rename_view.update(cx, |this, cx| {
                                this.open_rename_track_dialog(index, window, cx)
                            });
                        }),
                )
                .item(
                    PopupMenuItem::new("删除")
                        .danger()
                        .on_click(move |_, _window, cx| {
                            delete_view.update(cx, |this, cx| {
                                this.remove_track(index, cx);
                            });
                        }),
                )
            })
            .into_any_element()
    }

    // ───────────────────────── 播放控制与进度条 ─────────────────────────

    fn render_transport_row(&self, cx: &mut Context<Self>) -> Div {
        let playing = self.snapshot.status == EngineStatus::Playing;
        let (play_label, play_icon) = if playing {
            ("暂停", IconName::Pause)
        } else if self.snapshot.status == EngineStatus::Paused {
            ("继续", IconName::Play)
        } else {
            ("播放", IconName::Play)
        };
        let (hotkey_text, hotkey_bg, hotkey_fg) = if cfg!(target_family = "wasm") {
            ("F12 不可用", col(SURFACE_2), col(MUTED))
        } else if self.hotkey_error.is_some() {
            ("F12 被占用", col(AMBER_DARK), col(AMBER))
        } else if self.hotkey_registered {
            ("F12 就绪", col(GREEN_DARK), col(GREEN))
        } else {
            ("F12 注册中", col(SURFACE_2), col(MUTED))
        };
        let decompose_button = if self.config.decompose {
            Button::new("decompose-toggle").with_size(Size::Medium).shadow_xs().primary()
        } else {
            Button::new("decompose-toggle").with_size(Size::Medium).shadow_xs()
        };
        let audition_active = self.snapshot.audition;
        let audition_button = if audition_active {
            Button::new("audition-toggle").with_size(Size::Medium).shadow_xs().primary()
        } else {
            Button::new("audition-toggle").with_size(Size::Medium).shadow_xs()
        };
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .h(px(32.))
            .flex_shrink_0()
            .child(
                Button::new("transport-prev")
                    .with_size(Size::Medium).shadow_xs()
                    .icon(IconName::ChevronLeft)
                    .label("上一曲")
                    .on_click(cx.listener(|this, _, _, cx| this.skip_track(-1, cx))),
            )
            .child(
                Button::new("transport-play")
                    .with_size(Size::Medium).shadow_xs()
                    .primary()
                    .icon(play_icon)
                    .label(play_label)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_playback_click(cx))),
            )
            .child(
                Button::new("transport-stop")
                    .with_size(Size::Medium).shadow_xs()
                    .icon(IconName::Square)
                    .label("停止")
                    .on_click(cx.listener(|this, _, _, cx| this.stop_playback(cx))),
            )
            .child(
                Button::new("transport-next")
                    .with_size(Size::Medium).shadow_xs()
                    .icon(IconName::ChevronRight)
                    .label("下一曲")
                    .on_click(cx.listener(|this, _, _, cx| this.skip_track(1, cx))),
            )
            .child(Self::render_toolbar_separator())
            .child(
                Button::new("speed-menu")
                    .with_size(Size::Medium)
                    .shadow_xs()
                    .icon(gpui_kit::assets::IconName::Gauge)
                    .label(format!("倍速 {:.1}×", self.config.speed))
                    .dropdown_menu_with_anchor(Anchor::TopLeft, {
                        let view = cx.entity();
                        let current = self.config.speed;
                        move |menu, _window, _cx| {
                            let mut menu = menu
                                .min_w(px(160.))
                                .label("播放倍速")
                                .separator();
                            for speed in [2.0_f64, 1.5, 1.0, 0.5] {
                                let view = view.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(format!("{speed:.1}×"))
                                        .checked((current - speed).abs() < 1e-6)
                                        .on_click(move |_, _, cx| {
                                            view.update(cx, |this, cx| {
                                                this.set_speed_preset(speed, cx)
                                            });
                                        }),
                                );
                            }
                            menu
                        }
                    }),
            )
            .child(
                Button::new("mode-cycle")
                    .with_size(Size::Medium).shadow_xs()
                    .icon(IconName::ChevronsUpDown)
                    .label(self.config.play_mode.label())
                    .on_click(cx.listener(|this, _, _, cx| this.cycle_play_mode(cx))),
            )
            .child(
                decompose_button
                    .icon(if self.config.decompose {
                        gpui_kit::assets::IconName::Music
                    } else {
                        gpui_kit::assets::IconName::Music2
                    })
                    .label(if self.config.decompose {
                        "和弦分解"
                    } else {
                        "单音模式"
                    })
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.config.decompose;
                        this.toggle_decompose(next, cx)
                    })),
            )
            .child(
                audition_button
                    .icon(IconName::Mic)
                    .label("试听模式")
                    .tooltip(if audition_active {
                        "关闭试听模式，恢复正常按键演奏"
                    } else {
                        "通过内置 MIDI 播放器试听所选曲目，不向游戏发送按键"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_audition_mode(cx))),
            )
            .child(div().flex_1())
            .child(pill(hotkey_text, hotkey_bg, hotkey_fg))
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(col(MUTED))
                    .child("全局播放 / 暂停"),
            )
    }

    fn render_progress_row(&self, cx: &mut Context<Self>) -> Div {
        let duration = self
            .midi
            .as_ref()
            .map(|midi| midi.length)
            .unwrap_or(0.0)
            .max(0.0);
        let current = self.snapshot.current_time.clamp(0.0, duration.max(0.0));
        let view = cx.entity();
        let denominator = duration.max(0.0001);
        let a_frac = self.ab_a.map(|a| (a / denominator).clamp(0.0, 1.0) as f32);
        let b_frac = self.ab_b.map(|b| (b / denominator).clamp(0.0, 1.0) as f32);
        let marker = |fraction: f32, color: u32| -> AnyElement {
            div()
                .absolute()
                .top(px(0.))
                .left(relative(fraction))
                .ml(px(-7.))
                .w(px(14.))
                .h(px(16.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(16.))
                        .text_color(col(color))
                        .child("▼"),
                )
                .into_any_element()
        };
        let mut overlays: Vec<AnyElement> = Vec::new();
        if let (Some(a), Some(b)) = (a_frac, b_frac) {
            if b > a {
                overlays.push(
                    div()
                        .absolute()
                        .top(px(18.))
                        .h(px(11.))
                        .left(relative(a))
                        .w(relative((b - a).max(0.001)))
                        .rounded(px(4.))
                        .bg(col(0xF59E0B).opacity(0.35))
                        .into_any_element(),
                );
            }
        }
        if let Some(a) = a_frac {
            overlays.push(marker(a, 0xEF4444));
        }
        if let Some(b) = b_frac {
            overlays.push(marker(b, 0x22C55E));
        }
        div()
            .h_flex()
            .items_center()
            .gap_3()
            .h(px(36.))
            .flex_shrink_0()
            .child(
                div()
                    .w(px(52.))
                    .text_size(px(11.5))
                    .font_family(if cfg!(target_family = "wasm") { "JetBrains Mono" } else { "Consolas" })
                    .text_color(col(TEXT_SOFT))
                    .child(format_time(current)),
            )
            .child(
                div()
                    .id("progress-area")
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(34.))
                    .on_prepaint(move |bounds, _, cx| {
                        view.update(cx, |this, _| {
                            this.roll_bounds = Some(bounds);
                        });
                    })
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_roll_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_roll_mouse_move))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_roll_mouse_up))
                    .child(
                        div()
                            .absolute()
                            .top(px(12.))
                            .left(px(0.))
                            .right(px(0.))
                            .child(Slider::new(&self.progress_slider).w_full()),
                    )
                    .children(overlays),
            )
            .child(
                div()
                    .w(px(52.))
                    .text_align(TextAlign::Right)
                    .text_size(px(11.5))
                    .font_family(if cfg!(target_family = "wasm") { "JetBrains Mono" } else { "Consolas" })
                    .text_color(col(MUTED))
                    .child(format_time(duration)),
            )
    }

    fn render_toolbar_separator() -> Div {
        div()
            .w(px(1.))
            .h(px(19.))
            .mx_1()
            .bg(col(BORDER))
    }

    fn render_latency_control(&self) -> Div {
        div()
            .h_flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(col(TEXT_SOFT))
                    .child("延迟补偿"),
            )
            .child(
                div()
                    .w(px(108.))
                    .child(
                        NumberInput::new(&self.latency_input)
                            .with_size(Size::Medium)
                            .appearance(false)
                            .w_full()
                            .bg(col(SURFACE_3))
                            .rounded(px(CONTROL_RADIUS)),
                    ),
            )
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(col(MUTED))
                    .child("ms"),
            )
    }

    // ───────────────────────── 可动态添加的通道（默认 1 个，最多 8 个） ─────────────────────────

    fn render_channels_collapsible(&self, cx: &mut Context<Self>) -> Collapsible {
        let content = div()
            .id("channel-bars-scroll")
            .w_full()
            .max_h(px(168.))
            .overflow_y_scroll()
            .child(self.render_channel_bars(cx));
        Collapsible::new()
            .motion_id("channels-collapsible")
            .open(self.channels_expanded)
            .content(content)
    }

    fn render_channel_bars(&self, cx: &mut Context<Self>) -> Div {
        let channel_count = self
            .visible_channel_count()
            .min(self.config.channels.len())
            .min(self.window_combos.len())
            .min(self.transpose_inputs.len())
            .min(self.track_combos.len());
        let rows = (0..channel_count)
            .step_by(2)
            .map(|start| {
                div()
                    .h_flex()
                    .items_stretch()
                    .gap_2()
                    .w_full()
                    .children(
                        (start..(start + 2).min(channel_count))
                            .map(|index| self.render_channel_bar(index, cx)),
                    )
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .flex_shrink_0()
            .children(rows)
    }

    fn render_channel_bar(&self, index: usize, cx: &mut Context<Self>) -> Div {
        let Some(channel) = self.config.channels.get(index) else {
            return div();
        };
        let enabled = channel.enabled;
        let channel_toggle = if enabled {
            Button::new(("channel-toggle", index))
                .with_size(Size::Medium)
                .shadow_xs()
                .primary()
        } else {
            Button::new(("channel-toggle", index))
                .with_size(Size::Medium)
                .shadow_xs()
        };
        let dim = if enabled { 1.0 } else { 0.68 };
        card()
            .h(px(36.))
            .flex_1()
            .min_w_0()
            .h_flex()
            .items_center()
            .gap_2()
            .px_2()
            .opacity(dim)
            .child(
                channel_toggle
                    .label(format!("通道{}", index + 1))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_channel_enabled(index, !enabled, cx)
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Combobox::new(&self.window_combos[index])
                            .with_size(Size::Medium)
                            .w_full()
                            .placeholder("未选择")
                            .search_placeholder("搜索窗口标题、进程或 PID…")
                            .menu_width(px(420.))
                            .menu_max_h(px(300.))
                            .variable_item_height(true)
                            .render_trigger(|trigger, _window, _cx| {
                                let selected = trigger
                                    .selection()
                                    .first()
                                    .map(|(_, item)| (item.icon.clone(), item.title.clone()));
                                match selected {
                                    Some((icon_name, title)) => div()
                                        .h_flex()
                                        .items_center()
                                        .gap_2()
                                        .min_w_0()
                                        .child(icon(icon_name, 15., col(MUTED)))
                                        .child(
                                            div()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .truncate()
                                                .child(title),
                                        )
                                        .into_any_element(),
                                    None => div()
                                        .text_color(col(MUTED))
                                        .child("未选择")
                                        .into_any_element(),
                                }
                            }),
                    ),
            )
            .child(
                div()
                    .w(px(96.))
                    .flex_shrink_0()
                    .child(
                        NumberInput::new(&self.transpose_inputs[index])
                            .with_size(Size::Medium)
                            .appearance(false)
                            .w_full()
                            .bg(col(SURFACE_3))
                            .rounded(px(CONTROL_RADIUS)),
                    ),
            )
            .child(
                div()
                    .w(px(108.))
                    .flex_shrink_0()
                    .child(
                        Combobox::new(&self.track_combos[index])
                            .with_size(Size::Medium)
                            .w_full()
                            .placeholder("全部音轨")
                            .menu_width(px(260.))
                            .menu_max_h(px(260.)),
                    ),
            )
    }

    fn render_control_groups(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let now_ms = NtpClock::global().now_unix_ms();
        let ntp_text = if self.ntp.synced {
            format!("NTP {}", format_local_time(now_ms, "%H:%M:%S"))
        } else if self.ntp.syncing {
            "NTP 同步中…".into()
        } else {
            "NTP 未同步".into()
        };
        let scheduled = self.snapshot.status == EngineStatus::Scheduled;
        let toggle_schedule = if scheduled {
            Button::new("schedule-toggle").with_size(Size::Medium).shadow_xs().danger().label("取消定时")
        } else {
            Button::new("schedule-toggle").with_size(Size::Medium).shadow_xs().primary().label("定时")
        };
        GroupBox::new()
            .id("bottom-dock")
            .border_1()
            .border_color(col(BORDER_SOFT))
            .rounded(px(CONTROL_RADIUS))
            .bg(col(SURFACE))
            .shadow_xs()
            .p_2()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_1()
                    .w_full()
                    .child(
                        Button::new("keymap-load")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::FolderOpen)
                            .label("加载键位")
                            .tooltip(format!("当前键位：{}", self.config.keymap_name))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_picker(PickerKind::Keymap, window, cx)
                            })),
                    )
                    .child(
                        Button::new("keymap-save")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::FileText)
                            .label("保存键位")
                            .on_click(cx.listener(|this, _, _, cx| this.export_keymap(cx))),
                    )
                    .child(
                        Button::new("keymap-reset")
                            .with_size(Size::Medium).shadow_xs()
                            .icon(IconName::RefreshCw)
                            .label("重置键位")
                            .on_click(cx.listener(|this, _, window, cx| this.reset_keymap_default(window, cx))),
                    )
                    .child(Self::render_toolbar_separator())
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(TEXT_SOFT))
                            .child("音域"),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_family(if cfg!(target_family = "wasm") { "JetBrains Mono" } else { "Consolas" })
                            .text_color(col(TEXT_SOFT))
                            .child(format!("{} ↔ {}", self.config.pitch_min, self.config.pitch_max)),
                    )
                    .child(Self::render_toolbar_separator())
                    .child(self.render_latency_control())
                    .child(Self::render_toolbar_separator())
                    .child(small_caps("定时", col(MUTED)))
                    .child(
                        div().w(px(100.)).child(
                            Input::new(&self.schedule_input)
                                .with_size(Size::Medium).shadow_xs()
                                .prefix(icon(IconName::Calendar, 13., col(MUTED))),
                        ),
                    )
                    .child(toggle_schedule.on_click(cx.listener(|this, _, _, cx| {
                        if this.snapshot.status == EngineStatus::Scheduled {
                            this.cancel_schedule(cx)
                        } else {
                            this.schedule_from_input(cx)
                        }
                    })))
                    .child(
                        Button::new("ntp-chip")
                            .with_size(Size::Medium).shadow_xs()
                            .ghost().shadow_xs()
                            .icon(IconName::RefreshCw)
                            .label(ntp_text)
                            .on_click(cx.listener(|this, _, _, cx| this.sync_ntp(cx)))
                    )
                    .child(div().flex_1())
                    .child(
                        Toggle::new("channels-toggle")
                            .with_size(Size::Medium)
                            .checked(self.channels_expanded)
                            .bg(col(SURFACE_2))
                            .rounded(px(CONTROL_RADIUS))
                            .icon(gpui_kit::assets::IconName::SlidersHorizontal)
                            .label(if self.channels_expanded { " 收起通道" } else { " 打开通道" })
                            .icon(if self.channels_expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .on_click(cx.listener(|this, checked, _, cx| {
                                this.channels_expanded = *checked;
                                cx.notify();
                            })),
                    ),
            )
    }

    fn render_status_bar(&self, _window: &mut Window, cx: &mut Context<Self>) -> Div {
        let (status_text, status_color) = if let Some(toast) = &self.toast {
            let color = match toast.kind {
                ToastKind::Info => col(BLUE),
                ToastKind::Success => col(GREEN),
                ToastKind::Warning => col(AMBER),
                ToastKind::Error => col(ROSE),
            };
            (toast.message.clone(), color)
        } else if self.active_tab == AppTab::Online {
            (
                "联网内容 · 搜索 MidiShow 曲库并下载 MIDI · 下载后加入当前播放列表".into(),
                col(MUTED),
            )
        } else if self.active_tab == AppTab::Ai {
            (
                match &self.ai_transcription {
                    AiTranscriptionState::Idle => {
                        "AI 音乐转 MIDI · 上传文件 → 开始转换 → 选择保存到的列表".to_string()
                    }
                    AiTranscriptionState::Selected { .. } => {
                        "AI 音乐转 MIDI · 文件已上传，点击「开始转换」".to_string()
                    }
                    AiTranscriptionState::Working { stage, progress, .. } => format!(
                        "AI 音乐转 MIDI · {stage} · {:.0}%",
                        progress.clamp(0.0, 1.0) * 100.0
                    ),
                    AiTranscriptionState::Adjusting { .. } => {
                        "AI 音乐转 MIDI · 修改与调整 · 调整速度或拍号后进入下一步".to_string()
                    }
                    AiTranscriptionState::Ready { .. } => {
                        "AI 音乐转 MIDI · MIDI 已生成，请选择要保存到的列表".to_string()
                    }
                    AiTranscriptionState::Failed { .. } => {
                        "AI 音乐转 MIDI · 转换失败，可重新开始转换".to_string()
                    }
                },
                col(MUTED),
            )
        } else if self.active_tab == AppTab::Settings {
            (
                "全局设置 · 修改会立即保存到 config.ini；播放列表、键位映射与 MIDI 文件不受影响"
                    .to_string(),
                col(MUTED),
            )
        } else if self.snapshot.status == EngineStatus::Scheduled {
            if let Some(original) = self.schedule_original_target_ms {
                let remaining = (original - NtpClock::global().now_unix_ms()).max(0.0);
                (
                    format!(
                        "定时播放已设定：{} · 还有 {}",
                        format_local_time(original, "%H:%M:%S"),
                        format_duration_ms(remaining)
                    ),
                    col(AMBER),
                )
            } else {
                ("定时播放已设定，等待开始".into(), col(AMBER))
            }
        } else if self.snapshot.audition {
            let text = if self.snapshot.status == EngineStatus::Playing {
                "试听模式 · 正在通过内置 MIDI 播放器试听所选 MIDI（不向游戏发送按键）"
            } else if self.snapshot.status == EngineStatus::Paused {
                "试听模式 · 已暂停 · 点击继续试听（不向游戏发送按键）"
            } else {
                "试听模式 · 点击播放试听所选 MIDI（不向游戏发送按键）"
            };
            (text.into(), col(GREEN))
        } else {
            (
                "就绪 · 导入 MIDI 后选择游戏窗口与「燕云十六声」键位，即可自动演奏 · 右键进度条设置 AB 循环"
                    .into(),
                col(MUTED),
            )
        };
        let current_file = self
            .loaded_path
            .as_deref()
            .map(file_stem)
            .unwrap_or_else(|| "未选择文件".into());
        let bpm_text = match &self.midi {
            Some(midi) => format!(
                "BPM: {:.0} | {}/{}",
                midi.bpm, midi.time_signature.0, midi.time_signature.1
            ),
            None => "BPM: --".into(),
        };
        div()
            .h_flex()
            .items_center()
            .justify_between()
            .gap_4()
            .h(px(32.))
            .flex_shrink_0()
            .px_5()
            .bg(col(SIDEBAR))
            .border_t_1()
            .border_color(col(BORDER_SOFT))
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .min_w_0()
                    .child(dot(status_color, 5.))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(TEXT_SOFT))
                            .child(truncate(&status_text, 98)),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .gap_2()
                    .flex_shrink_0()
                    .child(
                        div()
                            .h_flex()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .w(px(170.))
                            .justify_end()
                            .child(icon(IconName::FileText, 14., col(MUTED)))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(if self.midi.is_some() { col(TEXT_SOFT) } else { col(MUTED) })
                                    .child(truncate(&current_file, 42)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(col(ACCENT_HOVER))
                            .child(bpm_text),
                    )
                    .child(
                        if self.elevated {
                            pill("管理员", col(MINT_DARK), col(MINT)).into_any_element()
                        } else {
                            Button::new("auth-chip")
                                .with_size(Size::Medium).shadow_xs()
                                .label("标准权限 · 点击提权")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.restart_as_admin(window, cx)
                                }))
                                .into_any_element()
                        },
                    ),
            )
    }

    // ───────────────────────── 文本对话框 ─────────────────────────

    fn render_dialog_overlay(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.dialog.as_ref()?;
        let needs_input = matches!(
            dialog.kind,
            DialogKind::NewPlaylist
                | DialogKind::RenamePlaylist(_)
                | DialogKind::RenameAiMidi
                | DialogKind::RenameTrack(_)
        );
        let confirm = if dialog.danger {
            Button::new("dialog-confirm").danger()
        } else {
            Button::new("dialog-confirm").primary()
        };
        let panel = card()
            .w(px(440.))
            .p_6()
            .gap_4()
            .bg(col(SURFACE))
            .border_color(col(BORDER))
            .shadow_2xl()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::BOLD)
                            .child(dialog.title.clone()),
                    )
                    .child(
                        round_button("dialog-close", IconName::Close, 28.).on_click(
                            cx.listener(|this, _, _, cx| this.close_dialog(cx)),
                        ),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(20.))
                    .text_color(col(MUTED))
                    .child(dialog.message.clone()),
            )
            .when(needs_input, |this| {
                this.child(Input::new(&self.dialog_input).w_full())
            })
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("dialog-cancel")
                            .with_size(Size::Medium).shadow_xs()
                            .label("取消")
                            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
                    )
                    .child(
                        confirm
                            .with_size(Size::Medium).shadow_xs()
                            .label(dialog.confirm_label.clone())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.confirm_dialog(window, cx)
                            })),
                    ),
            );
        Some(
            div()
                .id("dialog-backdrop")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(col(0x111827).opacity(0.28))
                .occlude()
                .child(panel)
                .into_any_element(),
        )
    }

    // ───────────────────────── 选择器（播放列表 / 窗口 / 音轨 / 键位） ─────────────────────────

    fn render_picker_overlay(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.picker.as_ref()?;
        let query = picker.query.trim().to_lowercase();
        let (title, subtitle, footer) = match picker.kind {
            PickerKind::Window(index) => (
                "选择目标窗口".to_string(),
                "选中后改用 PostMessage 向此窗口发送按键，不抢占焦点。".to_string(),
                format!("通道 {} · 窗口列表每 3 秒自动刷新", index + 1),
            ),
            PickerKind::Track(index) => (
                "选择音轨".to_string(),
                "仅播放此音轨；「全部音轨」会跳过第 10 通道打击乐。".to_string(),
                format!("通道 {} · 选中后立即生效", index + 1),
            ),
            PickerKind::Playlist => (
                "切换播放列表".to_string(),
                "选择要查看和播放的列表；每个列表独立保存。".to_string(),
                format!("共 {} 个播放列表", self.config.playlists.len()),
            ),
            PickerKind::Keymap => (
                "加载键位方案".to_string(),
                "选择内置预设、自定义映射，或从 TXT 文件导入。".to_string(),
                format!("当前使用：{}", self.config.keymap_name),
            ),
        };

        let mut option_rows: Vec<AnyElement> = Vec::new();
        match picker.kind {
            PickerKind::Window(index) => {
                let current_target = self
                    .config
                    .channels
                    .get(index)
                    .and_then(|channel| channel.window.as_ref());
                let none_selected = current_target.is_none();
                if query.is_empty() || "未选择 前台窗口 sendinput".contains(&query) {
                    option_rows.push(
                        Button::new("picker-window-none").ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(if none_selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                            .border_1()
                            .border_color(if none_selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                            .on_click(cx.listener(move |this, _, _, cx| this.choose_window(index, None, cx)))
                            .child(icon(IconName::Globe, 17., col(ACCENT_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("未选择 · 前台窗口（SendInput）"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child("将按键发送给当前拥有输入焦点的窗口；请保持游戏在前台。"),
                                    ),
                            )
                            .children(none_selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                            .into_any_element(),
                    );
                }
                for window_info in self.windows.iter().filter(|window| {
                    query.is_empty()
                        || window.title.to_lowercase().contains(&query)
                        || window.process.to_lowercase().contains(&query)
                        || window.pid.to_string().contains(&query)
                }) {
                    let selected = current_target.is_some_and(|target| target.hwnd == window_info.hwnd);
                    let window_info = window_info.clone();
                    let window_id = window_info.hwnd;
                    let window_for_click = window_info.clone();
                    option_rows.push(
                        Button::new(("picker-window", window_id as usize)).ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(if selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                            .border_1()
                            .border_color(if selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.choose_window(index, Some(&window_for_click), cx)
                            }))
                            .child(icon(IconName::Frame, 17., col(ACCENT_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(truncate(&window_info.title, 46)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child(format!(
                                                "{}  ·  PID {}",
                                                window_info.process, window_info.pid
                                            )),
                                    ),
                            )
                            .children(selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                            .into_any_element(),
                    );
                }
            }
            PickerKind::Track(index) => {
                let none_selected = self
                    .config
                    .channels
                    .get(index)
                    .is_some_and(|channel| channel.track.is_none());
                if query.is_empty() || "全部音轨 all".contains(&query) {
                    option_rows.push(
                        Button::new("picker-track-none").ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(if none_selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                            .border_1()
                            .border_color(if none_selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                            .on_click(cx.listener(move |this, _, _, cx| this.choose_track(index, None, cx)))
                            .child(icon(IconName::Play, 17., col(ACCENT_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("全部音轨"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child("跳过第 10 通道打击乐；所有音轨共用统一的智能八度移调"),
                                    ),
                            )
                            .children(none_selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                            .into_any_element(),
                    );
                }
                if let Some(midi) = &self.midi {
                    for (track_index, track) in midi.tracks.iter().enumerate() {
                        let display_name = track.display_name(track_index);
                        if !query.is_empty()
                            && !display_name.to_lowercase().contains(&query)
                            && !(track_index + 1).to_string().contains(&query)
                        {
                            continue;
                        }
                        let selected = self
                            .config
                            .channels
                            .get(index)
                            .is_some_and(|channel| channel.track == Some(track_index));
                        option_rows.push(
                            Button::new(("picker-track", track_index)).ghost().shadow_xs()
                            .h(px(58.))
                                .h_flex()
                                .items_center()
                                .gap_3()
                                .p_3()
                                .rounded(px(CONTROL_RADIUS))
                                .bg(if selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                                .border_1()
                                .border_color(if selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.choose_track(index, Some(track_index), cx)
                                }))
                                .child(icon(IconName::Play, 17., col(ACCENT_HOVER)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(2.))
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(format!(
                                                    "{:02} · {}",
                                                    track_index + 1,
                                                    truncate(&display_name, 38)
                                                )),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(col(MUTED))
                                                .child(format!("{} 个音符", track.note_count)),
                                        ),
                                )
                                .children(selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                                .into_any_element(),
                        );
                    }
                }
            }
            PickerKind::Playlist => {
                for (index, playlist) in self.config.playlists.iter().enumerate() {
                    if !query.is_empty() && !playlist.name.to_lowercase().contains(&query) {
                        continue;
                    }
                    let selected = index == self.config.current_playlist;
                    let playlist_name = playlist.name.clone();
                    let count = playlist.files.len();
                    option_rows.push(
                        Button::new(("picker-playlist", index)).ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(if selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                            .border_1()
                            .border_color(if selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_playlist_from_picker(index, window, cx)
                            }))
                            .child(icon(IconName::FolderOpen, 17., col(ACCENT_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(truncate(&playlist_name, 42)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child(format!("{count} 首曲目")),
                                    ),
                            )
                            .children(selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                            .into_any_element(),
                    );
                }
            }
            PickerKind::Keymap => {
                let mut items: Vec<(String, String, String, IconName)> = vec![
                    (
                        "FF14 默认键位".into(),
                        KEYMAP_FF14_ID.into(),
                        "37 个映射 · 目标音域 48–84".into(),
                        IconName::Star,
                    ),
                    (
                        "燕云十六声".into(),
                        KEYMAP_YYS_ID.into(),
                        "36 个映射 · 目标音域 48–83 · 含 Shift / Ctrl 修饰".into(),
                        IconName::Asterisk,
                    ),
                ];
                for (name, source) in &self.custom_keymaps {
                    items.push((
                        name.clone(),
                        source.clone(),
                        "自定义 TXT 方案".into(),
                        IconName::FileText,
                    ));
                }
                for (index, (name, source, subtitle, icon_name)) in items.into_iter().enumerate() {
                    if !query.is_empty()
                        && !name.to_lowercase().contains(&query)
                        && !subtitle.to_lowercase().contains(&query)
                    {
                        continue;
                    }
                    let selected = self.config.keymap_source == source;
                    let source_for_click = source.clone();
                    let name_for_click = name.clone();
                    option_rows.push(
                        Button::new(("picker-keymap", index)).ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(if selected { col(ACCENT_SOFT) } else { col(SURFACE) })
                            .border_1()
                            .border_color(if selected { col(ACCENT).opacity(0.5) } else { col(BORDER_SOFT) })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_keymap_from_picker(
                                    &source_for_click,
                                    &name_for_click,
                                    window,
                                    cx,
                                )
                            }))
                            .child(icon(icon_name, 17., col(ACCENT_HOVER)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child(subtitle),
                                    ),
                            )
                            .children(selected.then(|| icon(IconName::Check, 16., col(ACCENT_HOVER))))
                            .into_any_element(),
                    );
                }
                if query.is_empty()
                    || "导入 txt 文件自定义键位".contains(&query)
                    || "import".contains(&query)
                {
                    option_rows.push(
                        Button::new("picker-keymap-import").ghost().shadow_xs()
                            .h(px(58.))
                            .h_flex()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded(px(CONTROL_RADIUS))
                            .bg(col(SURFACE_2))
                            .border_1()
                            .border_color(col(BORDER))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.picker = None;
                                this.import_keymap(window, cx);
                            }))
                            .child(icon(IconName::FolderOpen, 17., col(MINT)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child("从 TXT 文件导入…"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(col(MUTED))
                                            .child("支持 UTF-8 / GBK 等编码；导入后自动设为当前键位"),
                                    ),
                            )
                            .into_any_element(),
                    );
                }
            }
        }

        let empty_text = match picker.kind {
            PickerKind::Window(_) => "没有匹配的可见窗口。请确认游戏已经启动，或换一个关键词。",
            PickerKind::Track(_) => {
                if self.midi.is_none() {
                    "尚未载入 MIDI。请先在播放列表中选择一首曲目，再选择具体音轨。"
                } else {
                    "没有匹配的音轨。"
                }
            }
            PickerKind::Playlist => "没有匹配的播放列表。",
            PickerKind::Keymap => "没有匹配的键位方案。",
        };
        let list = div()
            .id("picker-options")
            .flex()
            .flex_col()
            .gap_2()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .pr_1()
            .when(option_rows.is_empty(), |this| {
                this.child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .text_size(px(12.))
                        .text_color(col(MUTED))
                        .child(empty_text),
                )
            })
            .children(option_rows);
        let _ = window;
        let panel = card()
            .w(px(610.))
            .h(px(552.))
            .p_5()
            .gap_3()
            .bg(col(SURFACE))
            .border_color(col(BORDER))
            .shadow_2xl()
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(col(MUTED))
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        round_button("picker-close", IconName::Close, 28.).on_click(
                            cx.listener(|this, _, _, cx| this.close_picker(cx)),
                        ),
                    ),
            )
            .child(
                Input::new(&self.picker_input)
                    .prefix(icon(IconName::Search, 15., col(MUTED))),
            )
            .child(list)
            .child(
                div()
                    .h_flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(col(FAINT))
                            .child(truncate(&footer, 62)),
                    )
                    .child(
                        Button::new("picker-cancel")
                            .with_size(Size::Medium).shadow_xs()
                            .label("取消")
                            .on_click(cx.listener(|this, _, _, cx| this.close_picker(cx))),
                    ),
            );
        Some(
            div()
                .id("picker-backdrop")
                .absolute()
                .top(px(0.))
                .left(px(0.))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(col(0x111827).opacity(0.28))
                .occlude()
                .child(panel)
                .into_any_element(),
        )
    }
}

/// 统一使用 GPUI Kit 的 `Button` 作为图标按钮，替代任何自绘按钮。
/// 提取联网下载文件名末尾的 ` [数字]` 曲目编号，返回（编号, 去掉编号后的歌名）。
/// 磁盘文件名保持不变，只在播放列表中改用以 Tag 形式显示。
fn split_playlist_number(title: &str) -> (Option<&str>, &str) {
    let trimmed = title.trim_end();
    if let Some(open) = trimmed.rfind(" [") {
        let tail = &trimmed[open + 2..];
        if let Some(inner) = tail.strip_suffix(']') {
            if !inner.is_empty() && inner.chars().all(|character| character.is_ascii_digit()) {
                return (Some(inner), trimmed[..open].trim_end());
            }
        }
    }
    (None, trimmed)
}

fn round_button(id: impl Into<ElementId>, icon_name: impl Into<Icon>, _size: f32) -> Button {
    Button::new(id).with_size(Size::Medium).shadow_xs().icon(icon_name)
}

/// Segmented Toggle used by the AI conversion options. The selected segment is
/// rendered with the same near-black fill as primary actions and white text,
/// so the active choice is unmistakable against the light outline.
fn ai_option_toggle(id: &'static str, label: &'static str, checked: bool) -> Toggle {
    let toggle = Toggle::new(id)
        .label(label)
        .flex_1()
        .checked(checked);
    if checked {
        toggle
            .bg(col(ACCENT))
            .text_color(col(0xFFFFFF))
            .font_weight(FontWeight::SEMIBOLD)
    } else {
        toggle
            .text_color(col(TEXT_SOFT))
            .font_weight(FontWeight::MEDIUM)
    }
}

fn settings_card(title: &'static str, description: &'static str) -> Div {
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(CARD_RADIUS))
        .bg(col(SURFACE))
        .border_1()
        .border_color(col(BORDER_SOFT))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(col(TEXT))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(col(MUTED))
                        .child(description),
                ),
        )
}

fn settings_label(label: &'static str) -> Div {
    div()
        .w(px(124.))
        .flex_shrink_0()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(col(TEXT_SOFT))
        .child(label)
}

fn settings_small_text(text: &'static str) -> Div {
    div()
        .text_size(px(10.5))
        .text_color(col(MUTED))
        .child(text)
}

fn settings_pitch_value(value: u8) -> Div {
    div()
        .w(px(28.))
        .text_align(TextAlign::Center)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .font_family("Consolas")
        .child(value.to_string())
}
