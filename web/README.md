# GO_MIDI! · Rust Studio — Web

这是与桌面版共用 Rust 视图代码的 GPUI Kit WebAssembly 构建。浏览器需要支持 **WebGPU**（失败时自动回退 **WebGL2**），建议使用较新的 Chrome / Edge。

## 预览

构建产物在本仓库上级目录的 `dist/web/`。通过 HTTP 静态服务器打开（不能直接双击 `index.html`）：

```powershell
# 在仓库的上一级目录执行
python -m http.server 4173 --bind 127.0.0.1 --protocol HTTP/1.1 --directory dist/web
```

然后访问 <http://127.0.0.1:4173/>。页面会铺满浏览器视口并自适应尺寸，例如 1622×1036 的视口会得到同尺寸的 GPUI 画布。

`--protocol HTTP/1.1` 不能省略：在 Windows 上用 Python 3.12 的默认 HTTP/1.0 模式实测时，浏览器的 `go_midi_rust_bg.wasm` 请求在约 12 MB 处会被重置（`ERR_CONNECTION_RESET`）。HTTP/1.1 模式下已确认 22.07 MB 的 WASM 可完整加载。

## 重新构建

需要 Rust（stable，含 `wasm32-unknown-unknown` 目标）和与 `Cargo.lock` 一致的 `wasm-bindgen-cli`：

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
powershell -ExecutionPolicy Bypass -File scripts/build-web.ps1
```

脚本输出到 `../dist/web/`，也可以通过 `-OutDir` 指定目录。`web/fonts/` 中的 Inter、JetBrains Mono、Noto Sans SC 与 IBM Plex Sans 为 OFL 开源字体，随 WASM 内嵌；Noto Sans SC 使用 Regular / Medium / SemiBold / Bold 四个静态字重（OS/2 字重 400 / 500 / 600 / 700），覆盖界面文本与常用简体字集，让 GPUI 能按各控件的 `SM/MEDIUM/SEMIBOLD/BOLD` 字重请求选择对应字面。应用使用的 SVG 图标由 `gpui-kit-assets::icon_assets!` 在编译期内嵌。因此页面只有 HTML、JS、WASM、favicon 与一个只含 favicon 的 `assets/`，没有外部 CDN 或运行时图标请求。

## 当前 Web 能力边界

浏览器版保留共享的 GPUI 控件、列表、播放控制、倍速/音域/延迟/定时与通道设置界面的渲染。桌面专属能力在 Web 上做了安全占位：

- Windows 窗口枚举、`SendInput` / `PostMessage` 输入注入：不可用（不发送任何按键）
- 全局 F12 热键：不可用，状态栏会提示
- 本地文件/键位文件对话框、导出文件：不可用，会显示提示
- Windows MIDI 合成器试听：不可用
- NTP 网络校时：不可用，使用浏览器本地时间
- MidiShow 在线搜索/下载：不可用，会显示提示
- 后台播放线程：Web 版未启动（单线程 WebAssembly），播放按钮不会实际推进播放进度

以上边界都在 Rust 的 `#[cfg(target_family = "wasm")]` 路径或 Web 占位模块中，桌面 Windows 版本的行为与构建不受影响。
