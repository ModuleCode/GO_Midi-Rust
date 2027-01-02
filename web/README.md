# GO_MIDI! · Rust Studio — Web

这是与桌面版共用 Rust 视图代码的 GPUI Kit WebAssembly 构建。浏览器需要支持 **WebGPU**（失败时自动回退 **WebGL2**），建议使用较新的 Chrome / Edge。

## 预览

构建产物在本仓库上级目录的 `dist/web/`。通过 HTTP 静态服务器打开（不能直接双击 `index.html`）：

```powershell
# 在仓库的上一级目录执行
python -m http.server 4173 --bind 127.0.0.1 --protocol HTTP/1.1 --directory dist/web
```

然后访问 <http://127.0.0.1:4173/>。页面会铺满浏览器视口并自适应尺寸，例如 1622×1036 的视口会得到同尺寸的 GPUI 画布。

`--protocol HTTP/1.1` 不能省略：在 Windows 上用 Python 3.12 的默认 HTTP/1.0 模式实测时，浏览器的 `go_midi_rust_bg.wasm` 请求在约 12 MB 处会被重置（`ERR_CONNECTION_RESET`）。HTTP/1.1 模式下已确认 22.49 MB 的 WASM 可完整加载。

## 重新构建

需要 Rust（stable，含 `wasm32-unknown-unknown` 目标）和与 `Cargo.lock` 一致的 `wasm-bindgen-cli`：

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
powershell -ExecutionPolicy Bypass -File scripts/build-web.ps1
```

脚本输出到 `../dist/web/`，也可以通过 `-OutDir` 指定目录。`web/fonts/` 中的 Inter、JetBrains Mono、Noto Sans SC 与 IBM Plex Sans 为 OFL 开源字体，随 WASM 内嵌；Noto Sans SC 使用 Regular / Medium / SemiBold / Bold 四个静态字重（OS/2 字重 400 / 500 / 600 / 700），覆盖界面文本与常用简体字集，让 GPUI 能按各控件的 `SM/MEDIUM/SEMIBOLD/BOLD` 字重请求选择对应字面。应用使用的 SVG 图标由 `gpui-kit-assets::icon_assets!` 在编译期内嵌。页面自身只有 HTML、JS、WASM、favicon 与 `assets/`，不请求 CDN 或图标资源。AI 音乐转 MIDI 的 MuScriptor 推理在本机 Python 后台进行，不在浏览器内运行，也不需要 TensorFlow.js 或 jsDelivr。

## 当前 Web 能力边界

浏览器版与桌面版共享 GPUI 控件、MIDI 解析和规划代码。当前 Web 端可用：

- **导入本地 MIDI**：点击「导入文件」打开浏览器文件选择器，可一次选择多个 `.mid` / `.midi` 文件。文件在本次页面会话的内存中解析，并以虚拟路径 `Web MIDI/<文件名>` 加入播放列表；刷新页面后清空，不会写磁盘。
- **播放进度**：点击播放后，UI 的 33 ms 轮询调用 `Engine::web_tick` 推进时间、进度条和播放状态，不再依赖后台线程；播放/暂停/继续/停止、点击进度条跳转、倍速、AB 循环、自然结束和列表模式沿用共享引擎逻辑。
- **试听模式**：开启后通过浏览器 WebAudio 的振荡器合成发声（点击页面后由浏览器解锁音频）；这是简化的合成音色，不等同于 Windows MIDI 合成器。
- **MidiShow 在线搜索 / 下载**：顶部「联网内容」标签通过浏览器 `fetch` 调用同一个社区中转 API（`/api/search` 与 `/api/fetch`，其 CORS 响应允许当前来源），支持关键词搜索、上一页/下一页、播放列表目标选择、下载到播放列表、已下载标记和「已下载」跳转载入。下载文件经 MThd 校验和 `MidiFile::from_bytes` 解析后保存在页面内存，虚拟路径同样为 `Web MIDI/<曲名> [<id>].mid`；受 API 每日额度和网络可用性影响。
- **AI 音乐转 MIDI**：顶部「AI相关内容」Tab 使用 GPUI Kit `Stepper` 展示「上传文件」→「开始转换」→「修改与调整」→「选择保存到的列表」四步。第 2–4 步右上角都有「上一步」；转换中点它会中止当前 `fetch`，编辑页返回会保留已选音频以便重新转换，保存列表页返回会恢复卷帘与调整状态。
  识别后端已切换为开源 [MuScriptor](https://github.com/muscriptor/muscriptor)（Kyutai × Mirelo）的**本机 HTTP 后台**，不再是浏览器内的 Basic Pitch：默认地址为 `http://127.0.0.1:8222`（可在 `main.js` 加载前设置 `globalThis.__GO_MIDI_MUSCRIPTOR_URL` 覆盖）。运行前需在仓库根目录按 [backend/README.md](../backend/README.md) 安装依赖、接受 Hugging Face 上 MuScriptor 模型的 **CC BY-NC 4.0** 许可、设置 `HF_TOKEN`，并运行 `scripts/start-muscriptor.ps1`（或启动等价的、允许 CORS 的本机 MuScriptor 服务）。
  上传 MP3 / WAV / OGG / FLAC / M4A 音频（MuScriptor 后台单次上限 15 分钟）后不会自动开始；点击「开始转换」时，`main.js` 用 `FormData` POST `file` 与 `detect_tempo=best-effort` 到 `/transcribe`，通过 `fetch` SSE 解析 `progress`（`completed/total`）与 `transcription_complete`（base64 MIDI），再交给 WASM 的 `aiTranscriptionFinished`。音频只发送给本机后台，不请求外网模型 CDN；`.mid` 的乐器音轨由 MuScriptor 生成（可能多个乐器），不再强制拆成 Melody / Accompaniment 两轨。
  完成后进入第三步钢琴卷帘编辑界面：左侧按音轨着色显示音符与播放头，悬停某条乐器会淡化其它音轨；顶部「播放 / 暂停」通过专用试听 Engine / WebAudio 真正播放当前草稿，「跟随播放头」可切换视窗跟随；右侧「乐器」显示每条音轨的音符数，并提供 **S**（独奏）与静音按钮，静音和独奏会实时影响预览播放；「速度与小节」的跟随演奏 / 固定速度两个按钮平分整行，支持 ±2 / ×2 BPM 与 4/4、3/4、2/4、6/8 拍号；点击「下一步」后调整会重写草稿。第四步点击「选择播放列表」弹出与在线下载同款的菜单；选择当前列表会立即载入，选择其它列表则只加入该列表。生成的曲目显示在 `AI MIDI/<源文件名> (AI).mid` 并保存在页面内存；识别结果为实验性转录，可能包含误差。
- 通道开合、列表搜索过滤、播放列表切换等共享界面可用。

仍不可用：Windows 窗口枚举与 `SendInput` / `PostMessage` 按键注入（不向游戏窗口发送任何按键）、全局 F12 热键、键位导入/导出等其它文件对话框、NTP 网络校时。配置、下载结果与 AI 生成结果都不会落盘，刷新后播放列表和设置恢复默认。Windows 桌面版也使用同一个本机 MuScriptor 后台：桌面端通过 Rust 的 HTTP/SSE 客户端上传并接收 MIDI，不再内置 Basic Pitch 或模型权重；上传、进度、生成后选择播放列表的交互与 Web 版一致。

以上边界都在 Rust 的 `#[cfg(target_family = "wasm")]` 路径或 Web 占位模块中，桌面 Windows 版本的行为与构建不受影响。
