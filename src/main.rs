#![cfg_attr(not(target_family = "wasm"), windows_subsystem = "windows")]

#[cfg(target_family = "wasm")]
fn main() {}

#[cfg(not(target_family = "wasm"))]
mod app;
#[cfg(not(target_family = "wasm"))]
mod core;
#[cfg(not(target_family = "wasm"))]
mod theme;

#[cfg(not(target_family = "wasm"))]
use app::AppView;
#[cfg(not(target_family = "wasm"))]
use core::config::ConfigStore;
#[cfg(not(target_family = "wasm"))]
use gpui_kit::*;
#[cfg(not(target_family = "wasm"))]
use theme::apply_theme;

#[cfg(not(target_family = "wasm"))]
fn main() {
    // 发布版启动时自动请求管理员权限（游戏以管理员运行时 SendInput 需要同级权限）。
    // 设置 GO_MIDI_NO_ELEVATE=1 可跳过，方便开发调试或在状态栏手动提权。
    #[cfg(not(debug_assertions))]
    {
        if !core::platform::is_elevated() && std::env::var_os("GO_MIDI_NO_ELEVATE").is_none() {
            if core::platform::relaunch_as_admin() {
                return;
            }
        }
    }

    let store = ConfigStore::discover();
    let (mut config, startup_notice) = store.load();
    config.sanitize();

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(72.0), px(42.0)),
            size(px(config.window_width), px(config.window_height)),
        ))),
        window_min_size: Some(size(px(1000.0), px(600.0))),
        // 保留 Windows 原生标题栏：可拖动、最小化、最大化和关闭窗口。
        titlebar: Some(TitlebarOptions {
            title: Some("GO_MIDI! · Rust Studio".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        focus: true,
        show: true,
        ..Default::default()
    };

    application()
        .with_assets(assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            apply_theme(cx);

            let opening = open_window(options, cx, move |window, cx| {
                window.set_window_title("GO_MIDI! · Rust Studio");
                cx.new(|cx| {
                    AppView::new(
                        window,
                        cx,
                        store.clone(),
                        config.clone(),
                        startup_notice.clone(),
                    )
                })
            });
            cx.spawn(async move |_| {
                let _ = opening.await?;
                anyhow::Ok(())
            })
            .detach_and_log_err(cx);

            // 单窗口应用：最后一个窗口关闭即退出；AppView 的 Drop 会停止 F12 热键并安全释放按键。
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
        });
}
