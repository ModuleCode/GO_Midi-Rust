# 构建与验证记录

日期：2027-01-01（Asia/Shanghai）

## 工具链

- Rust：`rustc 1.101.0 (4fe83d837 2026-12-22)`，`cargo 1.101.0 (6b5fa479c 2026-12-16)`
- 目标：`x86_64-pc-windows-msvc`
- Visual Studio Build Tools 2022 `17.14.47`，MSVC `14.44.35207`
- CMake `4.5.2`
- GPUI Kit `1.2.0`（`Cargo.lock` 已锁定）

## 单元测试

命令：

```powershell
cargo test
```

结果：

```text
test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s
```

覆盖：MIDI Format 0/1、变速、SMPTE、running status、错误边界；键位解析/修饰键/两套内置预设/编码；智能移调、冲突消解、和弦分解；配置 Unicode 往返、播放列表导航与重命名约束；SNTP 包解析、校验及加权聚合；引擎加载、播放、暂停、跳转、配置热更新、自然结束、AB 循环、定时；定时时间解析会拒绝非法输入。

## Web / WebAssembly 构建与验证

工具链：Rust 1.101.0 的 `wasm32-unknown-unknown` 目标、`wasm-bindgen-cli 0.2.132`。在仓库目录执行：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-web.ps1
```

构建成功，输出到仓库上级的 `dist/web/`：`go_midi_rust_bg.wasm`（22.65 MB）、`go_midi_rust.js`（0.16 MB）、`index.html`、`main.js`、`README.md` 与 `assets/app-icon-256.png`。`cargo check --lib --target wasm32-unknown-unknown` 也通过（仅 wasm 平台下桌面专属代码的 dead-code 警告）。字体随 WASM 内嵌，应用图标与界面使用的 SVG 由 `gpui_kit_assets::icon_assets!` 编译期内嵌，页面不请求外部 CDN。AI 音乐转 MIDI 使用本机 MuScriptor 后台（见 `backend/README.md`）；使用前需单独启动该 Python/PyTorch 服务。

静态服务（在仓库的上一级目录执行）：

```powershell
python -m http.server 4173 --bind 127.0.0.1 --protocol HTTP/1.1 --directory dist/web
```

验证环境：Microsoft Edge 159.0.4402.78，headless 模式加 `--enable-gpu --enable-unsafe-swiftshader --use-angle=swiftshader --disable-extensions`，视口 1622×1036。

已确认：

- 页面进入 `document.readyState === "complete"`，loading 层被移除，`<canvas>` 为 1622×1036，标题为 `GO_MIDI! · Rust Studio`。GPUI 日志显示 WebGPU 探测失败后回退 WebGL（ANGLE / SwiftShader）成功；无 WASM panic 或资源加载失败日志，只有不影响渲染的默认字体族回退警告。
- 点击底部「打开通道」后按钮文字变为「收起通道」，画布下方展开显示「通道1」通道条；点击「导入文件」后底部状态栏显示「Web 版暂不支持导入本地 MIDI 文件」（这是初始版本的行为；16:10 条目已改为浏览器文件选择器导入）。另可看到状态「F12 不可用」。截图见 [初始界面](preview-web.png)、[通道展开](preview-web-channels.png)、[不支持本地导入提示](preview-web-unsupported.png)。
- Python 3.12 自带 `http.server` 的默认 HTTP/1.0 模式在该环境会在约 12 MB 处重置长连接（浏览器报 `ERR_CONNECTION_RESET`，WASM 加载被中断）；加上 `--protocol HTTP/1.1` 后，22.65 MB 的 WASM 可完整下载并运行。README 中的预览命令因此显式指定 HTTP/1.1。
- Web 改动后重新运行 Windows 目标的 `cargo test`，结果仍为 **39 passed; 0 failed**。Windows 版 Release 重新构建与记录见下。
- Web 改动后的 Windows Release 使用 `GO_MIDI_NO_ELEVATE=1`、`GO_MIDI_DISABLE_INPUT=1`、临时 `GO_MIDI_CONFIG_DIR` 启动并载入 `dist/samples/晨光即兴曲.mid`：5 秒后进程存活、`Responding=True`、窗口标题为 `GO_MIDI! · Rust Studio`，关闭主窗口后正常退出。
- Web 正文字重修正（2027-01-02 15:35）：原来的 `Noto Sans SC Thin`（仅 100 字重）替换为从 Google Fonts 官方 Noto Sans SC 可变字体实例化、并按界面文本子集化的 Regular / Medium / SemiBold / Bold 四个静态字重（OS/2 400 / 500 / 600 / 700，每个 4512 个 Unicode 码位、4849 个字形）。`theme.rs` 的 wasm `font_family` 改为 `Noto Sans SC`，`web.rs` 内嵌四个字重，使 `.font_weight(MEDIUM / SEMIBOLD / BOLD)` 能匹配真实字面。WASM 由 18.39 MB 增至 22.07 MB。Edge 159 headless（SwiftShader WebGL2）在 1622×1036 与 1000×740 视口下重新验证：布局无裁切、无 Noto 字体匹配警告；相对调整前 1622×1036 截图，深色像素（灰度 <120）从 9266 增至 13610；通道展开与「暂不支持导入本地 MIDI 文件」提示仍正常（导入行为随后于 16:10 更新）。Windows `cargo test` 仍为 39 项通过。
- Web 本地 MIDI 导入与真实播放（2027-01-02 16:10）：新增 JS `<input type=file multiple>` / WASM 队列桥与 `Engine::web_tick` 轮询时钟。Edge 159 headless SwiftShader WebGL2（1622×1036）下通过真实浏览器文件选择器加载 `dist/samples/星河练习曲.mid`，列表显示「星河练习曲 · Web MIDI · 00:19 · 184 音符 · 5 音轨」及成功提示；点击播放约 2.6 秒后时间到 `00:03`，暂停后隔 1.2 秒的两张截图 SHA-256 一致，点击进度条约 50% 后到 `00:10`，点击尾端后到 `00:19` 并出现「播放完成」toast。开启试听模式后用 WebAudio 桥计数验证 1.8 秒内 53 次 note on/off 事件（29 on / 24 off），控制台无 JS/WASM 错误。1000×740 视口亦确认曲目行与底部控制无裁切。WASM 为 22.37 MB；重新运行 Windows `cargo test` 为 39 passed。
- Web MidiShow 在线搜索与下载（2027-01-02 16:24）：`online.rs` 新增基于浏览器 `fetch` 的异步 `web_search` / `web_download`，经 CORS 允许的 `https://midishow.tdgzs.top/api/search` 与 `/api/fetch` 获取结果和 MIDI 字节（`wasm-bindgen-futures` + `web-sys` RequestInit/Response）；`AppView` 用 `cx.spawn` 等待并更新结果/下载状态，旧搜索失效使用原 `online_request_seq` 保护。下载文件校验 `MThd` 后由 `MidiFile::from_bytes` 解析进入内存 `midi_cache`，虚拟路径为 `Web MIDI/<曲名> [<id>].mid`，加入所选播放列表并支持已下载标记、跳转载入和播放。Edge 159 headless（1622×1036）实测：切到「联网内容」，输入 `星` 回车后 20 条结果；点击首行「下载」→「默认列表」，约 3 秒后首行变绿色「已下载」，底栏显示 `星之所在 [15301] BPM:80 | 4/4`；点击「已下载」切回当前内容并显示 `星之所在 15301 · 02:59 · 888 音符 · 3 音轨`，点击播放 1.8 秒后到 `00:02`。控制台无 JS/WASM 错误。WASM 22.43 MB；Windows `cargo test` 仍为 39 passed。

- 顶部第三个 Tab「AI相关内容」（2027-01-02 17:26）：`AppTab` 新增 `Ai`，共享 `TabBar` 在「联网内容」后添加同名标签；选中索引/点击分发/右侧说明/状态栏均覆盖第三个分支，新增占位内容页（Bot 图标、标题「AI相关内容」、说明「这里将展示与 AI 相关的功能与内容。」与「敬请期待」标记）。Edge 159 headless WebGL2 在 1622×1036 与 1000×740 下验证新 Tab 位于「联网内容」右侧、下划线选中态正常、点击切换到占位页，并可依次切换回「当前内容」和「联网内容」，无布局裁切。桌面 Release 重建后启动载入窗口并正常关闭（窗口标题 `GO_MIDI! · Rust Studio`）。WASM 22.44 MB。

- Web AI 音乐转 MIDI（2027-01-02 18:30）：`AppTab::Ai` 从占位页改为上传歌曲生成 MIDI。`web/main.js` 通过浏览器文件选择器读取 MP3/WAV/OGG/FLAC/M4A，经 AudioContext 解码为 22.05 kHz 单声道后交给 `web/ai-transcribe-worker.js`；Worker 从 jsDelivr 加载 `@spotify/basic-pitch@1.0.1` / TensorFlow.js 与模型，识别音频并回传进度，JavaScript 最终编码为 120 BPM 单轨 MIDI，经 wasm `aiTranscriptionFinished` 事件回传 `AppView`。完成后显示「MIDI 已生成，要放到哪个列表？」，`选择播放列表` 弹出与在线下载一致的播放列表菜单，选中后写入 `AI MIDI/<文件名> (AI).mid` 的 `midi_cache`，当前列表立即载入。音频不上传，首次识别需联网下载模型（当时仅 Web 版支持；Windows 原生支持见下一节）。
- AI 功能验证（Edge 159 headless，1622×1036）：选择 4 秒合成旋律 `ai-test-melody.wav`，界面从「分析中 8%」进度页到「MIDI 已生成 · 15 个音符 · 时长 00:04」；点击「选择播放列表」看到 `默认列表 · 0 首`，选择后当前列表显示 `AI MIDI · 00:04 · 15 音符 · 1 音轨`，点击播放 1.9 秒后时间到 `00:02`，控制台无 JS/WASM 错误。WASM 22.49 MB；Windows `cargo test` 为 39 passed。

- Windows 原生 AI 音乐转 MIDI（2027-01-02 19:14）：`Cargo.toml` 为桌面目标新增 `basic-pitch-rs 0.2.1` 与 `basic-pitch-cli 0.2.1`；[`src/app/ai_native.rs`](../src/app/ai_native.rs) 用 symphonia / rubato 解码并重采样到 22.05 kHz 单声道，用 tract 后端运行内嵌 Basic Pitch 模型。`ProgressBackend` 在每个推理窗口后向 `AppView` 的 `NativeAiEvent` 通道回报真实进度，最多 4 线程；`start_ai_song_upload` 改为异步 rfd 音频选择器，后台线程名为 `go-midi-ai`，完成事件复用共享的 `finish_ai_transcription`，因此与 Web 版使用相同的「MIDI 已生成，要放到哪个列表？」菜单。同一提交重新构建 Web 包：WASM 23,584,947 字节（22.49 MB），Edge 159 headless 加载成功且 `window.__goMidiChooseAiSong` 桥接可用。
- Windows 原生 AI 验证：真实窗口通过 DPI-aware 鼠标点击切换「AI相关内容」并打开「选择要识别的歌曲」对话框，经文件名框粘贴路径上传 4 秒 `ai-test-melody.wav`；捕获到「正在识别音符… 10%」进度页，随后显示 `ai-test-melody (AI).mid · 8 个音符 · 时长 00:04`。点击「选择播放列表」出现「把 MIDI 放到哪个列表？」与 `默认列表 · 0 首`，选中后当前列表显示 `AI MIDI · 00:04 · 8 音符 · 2 音轨` 并提示「已加入播放列表『默认列表』」，点击播放后到达 `00:04 · 播放完成`。Windows 全量 `cargo test` 为 **40 passed; 0 failed**（包含新增的 `ai_native::tests::transcribes_melody_to_valid_midi`）。Windows 桌面 Release 为 41,129,984 字节，SHA-256 见下。

- AI 转 MIDI 三步 Stepper（2027-01-02 20:07）：新增 `AiTranscriptionState::Selected { source_name }`，`render_ai_tab` 顶部使用 GPUI Kit `Stepper::new("ai-transcription-stepper").selected_index(active_step).text_center(true)`，三项文案为「上传文件 / 开始转换 / 选择保存到的列表」；Idle 为第 1 步，已选/转换中/失败为第 2 步，Ready 为第 3 步。已选文件后不再自动转换：新增「开始转换」「重新上传」按钮；失败保留来源并提供「重新开始转换」「重新选择文件」。
- Windows 端将选择器拆为 `select_native_ai_audio`（只记录 `ai_native_source_path` 并进入 Selected）与 `start_ai_conversion` / `spawn_native_ai_transcription`（点击开始后才启动 `go-midi-ai` 线程）。Web 端新增 `aiTranscriptionSelected` wasm 导出与 `__goMidiStartAiTranscription` JS 入口；`main.js` 上传回调仅保存 `aiSelectedFile` 并上报文件名，开始按钮才调用 `transcribe`，成功后清空待选文件，失败时保留以便重试。
- Stepper 验证（Windows 调试构建的真实窗口 / Edge 159 headless WebGL2，1622×1036）：Windows 在 AI 页点击「上传文件」并选 `ai-test-melody.wav` 后停在 Step 2（状态「文件已就绪」，没有开始推理）；点击「开始转换」后实际捕获到「正在识别音符… 10%」；完成后 Step 3 三项连线并高亮，显示 `ai-test-melody (AI).mid · 8 个音符 · 时长 00:04`，点击「选择播放列表」→`默认列表 · 0 首` 后显示「已加入『默认列表』」，当前内容列表显示 `AI MIDI · 00:04 · 8 音符 · 2 音轨`。Web 同样确认：上传后停在 Step 2，点击「开始转换」后捕获「分析中 8%」，完成时 Step 3 显示 15 个音符，播放列表菜单可成功保存并载入。全量 `cargo test` 为 **40 passed; 0 failed**。Web 构建产物 WASM 23,643,592 字节（22.55 MB）、`go_midi_rust.js` 170,355 字节、`main.js` 11,782 字节。

- AI 主旋律/伴奏分轨与 midishow 落盘（2027-01-02 20:45）：Web 的 `ai-transcribe-worker.js` 与 Windows 的 `src/app/ai_native.rs` 都改为 Format 1 / 2 tracks / 480 PPQ 的自定义 MIDI 编码：`Melody`（通道 0，含 tempo、音轨名）与 `Accompaniment`（通道 1，含音轨名）。分流采用 skyline 启发式：按开始时间排序，同一时刻最高的音成为当前主旋律，主旋律持续期间出现的较低音归入伴奏，新主旋律开始时可接替。Web 的 `outputToNotesPoly` 改为模型默认阈值 0.5 / 0.3 / 5；单声部 4 秒测试从 15 个音符降到 10 个。Web 保持内存虚拟路径；Windows 的 `finish_ai_transcription` 调用 `write_ai_midi_to_disk`，在配置文件所在目录（默认即程序运行目录）创建 `midishow` 并写入 `<源文件名> (AI).mid`，重名时自动编号，播放列表存储该实际路径。
- 验证 Web（Edge 159 headless WebGL2，1622×1036）：4 秒单声部 `ai-test-melody.wav` 生成 10 音符 / 2 音轨；4 秒合成多声部 `ai-test-polyphonic.wav`（主旋律+和弦）生成 20 音符 / 时长 00:03，打开音轨下拉看到 `01 · Melody（8 音符）` 与 `02 · Accompaniment（12 音符）`，选择列表后当前列表显示 `2 音轨`。
- 验证 Windows（隔离运行目录中的调试构建实际窗口）：上传同一多声部测试音频，Step 3 显示 20 音符、时长 00:03 与「MIDI 已保存到 midishow 文件夹」。实际生成 `<运行目录>\midishow\ai-test-polyphonic (AI).mid`（253 字节）；解析得 Format 1、2 tracks、480 PPQ，`Melody` 8 个 note-on、`Accompaniment` 12 个 note-on，与 Web 一致。选定默认列表后配置写入该 .mid 的绝对路径，列表显示 `2 音轨`；关闭并重启应用后仍显示 1 首、2 音轨且可载入。全量 `cargo test` 为 **41 passed; 0 failed**（新增 `splits_chord_skyline_into_melody_and_accompaniment`，并加强旋律转写测试的音轨名与音轨数断言）。Web 构建 WASM 23,644,612 字节（22.55 MB）、`go_midi_rust.js` 170,355 字节、`main.js` 11,782 字节、`ai-transcribe-worker.js` 6,692 字节。

- AI 转 MIDI 新增「修改与调整」Stepper 步骤（2027-01-02）：`Stepper` 改为四步，「开始转换」后进入 `AiTranscriptionState::Adjusting`，确认后才是原来的「选择保存到的列表」。新增 `src/app/ai_editor.rs` 与 `AppView.ai_edit`：左侧深色钢琴卷帘按音轨着色（Melody 红、Accompaniment 绿）、按音高/时间比例布局、绘制小节线与青色播放头；顶部「播放 / 暂停」「跟随播放头」和时间读数；右侧「乐器」与「速度与小节」。速度可切换跟随演奏 / 固定速度、−2 / +2 / ×2，拍号可选 4/4 / 3/4 / 2/4 / 6/8，可恢复默认；`poll_ai_editor` 在 33 ms 轮询中推进预览播放头；后续已接入独立试听 Engine，改为真正的 MIDI 播放。确认时 `encode_adjusted_midi` 以新 BPM/拍号重写两个音轨，Windows 写回 midishow 文件，Web 更新内存草稿。
- 修改与调整的已完成验证：Windows 调试窗口实际进入第三步，卷帘中的 Melody 8 音符与 Accompaniment 12 音符计数正确，点击播放后播放头从 0 推进到 0.87 s；点击 +2 与拍号选择 3/4 后显示 122 BPM / 3/4，点击「下一步」进入第四步；重新解析 midishow 文件为 Format 1 / 2 tracks，tempo 事件 122 BPM、拍号 3/4、两音轨 note-on 仍为 8 与 12，选择默认列表后的信息栏显示 BPM: 122 | 3/4。Web 实际进入第三步并在点击下一步后进入第四步。新增 `ai_editor::tests::adjustment_rewrites_tempo_signature_and_note_duration`，全量 `cargo test` **42 passed; 0 failed**。Web 构建 WASM 23,728,719 字节（22.63 MB），详见后续构建记录。

- AI 调整页可听预览与音轨 S / 静音 / 悬停淡化（2027-01-02 21:40）：`AppView` 新增 `ai_preview_engine: Option<Arc<Engine>>` 与 `ensure_ai_preview_engine`；试听引擎独立于主引擎并启用 `set_audition_mode(true)`，1.0× 速度。`ai_preview_midi` 按 `solo_track` / `muted_tracks` 清除被排除音轨的 notes 后克隆草稿；`refresh_ai_preview_audio` 加载过滤后的 MIDI、按当前播放头 seek 并播放。Windows 用试听 Engine 的 GS Wavetable Synth；Web 在 `poll_ai_editor` 中调用试听引擎 `web_tick()` 经 WebAudio 输出。开始播放会停止主引擎当前播放；暂停、修改 BPM/拍号、确认导出与切离 AI Tab 时调用 `stop_ai_preview_playback` / `engine.pause` 停止试听并释放音。
- 乐器行尾部新增 S（独奏）与扬声器静音按钮，使用 `gpui-kit-assets` 的 `Volume2` / `VolumeX`（WebAssets 同步内嵌）；`solo_track: Option<usize>` 与 `muted_tracks: Vec<bool>` 即时影响预览 MIDI 与卷帘透明度。乐器行带 stateful `.id` 与 `.on_hover`，更新 `hovered_track` 后对除鼠标所指音轨外的音符和行内容降低 opacity；被静音/被独奏排除的音轨也会变淡。「跟随演奏 / 固定速度」按钮包装在 `flex_1` 容器中并 `w_full()`，平均铺满整行。
- 最后检查：Windows `cargo check`、wasm `cargo check` 与全量 `cargo test` 均通过（**42 passed; 0 failed**）。按用户“无需验证 Windows / Web 四步流程”的要求，本项未再执行端到端界面实测。Web 构建 WASM 23,743,072 字节（22.64 MB）。
- 后续调整：修改与调整页所有 Small 尺寸的 Button / Toggle 统一改为 Medium，以提高按钮高度；修改后 Windows 与 wasm `cargo check` 通过，按要求未再进行界面流程实测。
- AI 转 MIDI 第 2–4 步「上一步」（2027-01-03）：`render_ai_tab` 在 `active_step > 0` 时于状态标签前显示带 `ArrowLeft` 的 `ai-step-back` 按钮，调用 `AppView::ai_step_back`。状态转换：`Selected | Working | Failed → Idle`、`Adjusting → Selected { source_name }`、`Ready → Adjusting`（保留 `added_to` 和已保存的 `ai_edit`，缺失时由 `midi_cache` 重建 editor）。回退前调用 `stop_ai_preview_playback`。Native 的 `Working → Idle` 丢弃 `ai_native_rx` 与 `ai_native_source_path`；Web 新增 wasm 桥 `__goMidiCancelAiTranscription`，递增 `aiRun`、中止当前 fetch、清空选中文件，并清空待处理 `WebAiEvent`；转写 async 流程在各 await 后检查运行令牌。Web 转写完成后保留 `aiSelectedFile` 供 `Adjusting → Selected` 后再次转换。确认调整时不再清空 `ai_edit`，且 BPM 调整的时值基准改为当前草稿 `midi.bpm`，确保确认后返回再次编辑数值正确。此轮 Windows / wasm `cargo check`、Web `main.js` Node 语法检查与全量 `cargo test`（42 passed; 0 failed）通过；按之前要求未做四步界面实测。
- 转 MIDI 后端切换为 MuScriptor（2027-01-03）：移除 `basic-pitch-rs` / `basic-pitch-cli` Rust 依赖并从 `Cargo.lock` 删除，新增 `base64` 与 `reqwest` 的 `multipart` feature。`src/app/ai_native.rs` 现在是 `http://127.0.0.1:8222/transcribe` 的 HTTP/SSE 客户端：`go-midi-ai` 线程用阻塞 `reqwest` 上传 multipart（`file`、`detect_tempo=best-effort`、`X-Client-Id`），将 `progress.completed/total` 转发到 UI，将 `transcription_complete.data` base64 解码成 MIDI；网络/HTTP 错误转换成用户提示。新测试 `forwards_muscriptor_progress_events` 和 `decodes_muscriptor_completion_midi` 通过。`web/main.js` 改为 `fetch` POST `/transcribe` + ReadableStream SSE 解析，`AbortController` 支持上一步中止；删除 `web/ai-transcribe-worker.js`、Node worker 引用与 `build-web.ps1` 的拷贝，不再使用 jsDelivr/TensorFlow.js/Basic Pitch。`render.rs` 文案与 README、web README、reference 改为 MuScriptor 本机多乐器后端说明。
- MuScriptor 源码 vendoring、自动启动与 large 模型（2027-01-02）：把上游 commit `2d8f328` 的 `muscriptor/`、LICENSE、pyproject、README 与 UPSTREAM.md 放进 `third_party/muscriptor/`；`backend/requirements.txt` 用 editable 指向该源码，`backend/muscriptor_server.py` 在导入前将 vendored 路径置于 `sys.path` 首位。`.venv-muscriptor` 中 editable 安装确认 `muscriptor.__file__ = ...\third_party\muscriptor\muscriptor\__init__.py`。`ai_native.rs` 新增 `ManagedBackend`、候选根/Python 查找、端口选择、隐藏子进程启动、`/health` 轮询（900s 上限）、日志尾部错误与父进程 watchdog：点「开始转换」时自动启动 `backend/muscriptor_server.py --model large --parent-pid <pid>`，同一会话复用，桌面退出后后台结束。`DEFAULT_MODEL = "large"`，脚本默认 large 且新增 `-SetupOnly` / `-DType`。Python bridge 新增 `/go-midi/info`、读取多个 `.env` 路径、`--parent-pid`；`.gitignore` 忽略 `.env`。更新 README、reference、changelog 与 backend/README；本轮按用户要求不修改也不构建 Web 端。检查：`cargo check --lib` 通过；release 构建成功（`Finished release profile in 2m 06s`）；bridge `py_compile`、`--help`、PowerShell 语法解析通过。没有 `HF_TOKEN`，未下载 large 权重或运行真实推理。
- 开始转换页 CPU/GPU 与 small/medium/large Toggle（2027-01-02）：`render_ai_tab` 的 `Selected` 分支在按钮前加入两排 `ToggleGroup::new(...).outline().segmented().single()`：设备 `CPU` / `GPU`（`ai-device-toggle`，208px，等宽）与模型 `small` / `medium` / `large`（`ai-model-toggle`，312px，等宽），子 `Toggle` 各带 `.flex_1().checked(...)`；`on_click` 的 `&Vec<bool>` 转换为 `AppView::set_ai_device` / `set_ai_model_size`，写入 `AppConfig.ai_device` / `ai_model` 并 `save_config_quiet`。`config.ini` 的 `[General]` 增加 `AIDevice=cpu|gpu` 与 `AIModel=small|medium|large` 的解析/输出（旧配置自动默认）；`defaults_match_the_product_spec` 断言 CPU+large，`config_roundtrips_all_fields_and_unicode_paths` 覆盖 GPU+small 往返。
- 选项传递与后台切换：`spawn_native_ai_transcription` 将 `config.ai_model` / `ai_device` 传给 `ai_native::transcribe_file(path, midi_name, sender, model, device)`；`ensure_backend` 用 `model.key()` 与 `device.cli()`（CPU→cpu，GPU→cuda）启动/校验，`ManagedBackend` 记录 model/device，选中项或健康状态不符时先 kill/wait 旧后台再重启。GPU 且无 `GO_MIDI_MUSCRIPTOR_DTYPE` 时传 `--dtype float16`。启动进度串显示所选模型和 CPU/GPU。Rust 不再读取 `GO_MIDI_MUSCRIPTOR_MODEL` / `GO_MIDI_MUSCRIPTOR_DEVICE`。
- GPU 运行环境：原 `.venv-muscriptor` 是 Scoop Python 3.15 的无 CUDA 轮子版，已移到 `.research/muscriptor-venv-py315-cpu` 备份，并用本机 Python 3.12.14 重建 `.venv-muscriptor`：`torch 2.11.0+cu128`、`torchaudio 2.11.0+cu128`，`torch.cuda.is_available() == True`，1 个设备 `NVIDIA GeForce GTX 1650`（4096 MiB）。单起 `backend/muscriptor_server.py --model large --device cuda --dtype float16 --port 8233` 的直接探测在约 7 秒后 `/health` 200（权重已在本机缓存，模型加载成功），探测后已停止该服务。这不是 UI 端到端测试，也未测推理速度。`backend/requirements.txt` editable 路径修成 `./third_party/muscriptor`（需从仓库根运行）；`start-muscriptor.ps1` 改为绝对路径 `pip install -e <repo>/third_party/muscriptor`。
- 检查：`cargo check --release --lib` 通过；`cargo test --release --lib` 全量 **42 passed; 0 failed**（含新增配置往返断言）。按要求不修改、不构建 Web 端。
- 选中态对比度修正（2027-01-02）：ToggleGroup 默认 checked 的浅灰底不足辨认。`ai_option_toggle` 为选中段设置深色 `ACCENT` 背景、白色 `SEMIBOLD` 字，未选中段用 `TEXT_SOFT` 文字；7 个 Toggle 均改用该 helper。`cargo check --release --lib` 通过，未做界面截图验证。
- 乐器颜色去重与空音轨清理（2027-01-03）：`ai_editor.rs` 删除 4 色循环，改为 `TRACK_PALETTE`（23 个经色觉距离筛选的高对比度颜色）+ `track_color(index,total)`：前 8 色为红/蓝/黄/绿/紫/橙/青/粉，避免 evenly-spaced hue 造成的两个绿色被用户判定为重复；超过 23 条用黄金角扩展。卷帘音符与乐器侧栏色块共用。`MidiFile::remove_empty_tracks()` 删除 `notes_by_track` 为空的成对轨道、重排 `track_index` 与 `total_notes`。`finish_ai_transcription` 解析后若 `total_notes == 0` 则失败提示，否则先移除空轨，再调用提升为 `pub(crate)` 的 `encode_adjusted_midi` 写清理后的 MIDI（sidecar raw 字节不再直接落盘）。新增 `unique_track_colors_and_empty_track_cleanup` 覆盖 1–24 条音轨颜色无重复以及空轨移除后的索引/音轨数；`cargo test --release --lib` **43 passed; 0 failed**。本轮未构建 Web 端，未做界面截图验证。
- 调整页布局与试听修复（2027-01-03）：`ai-confirm-adjustments` 从 footer 移至 `render_ai_tab` header 的「上一步」之后（`confirm_ai_adjustments` 改 `pub(crate)`）。右侧 sidebar 添加 stateful id + `min_h_0().overflow_y_scroll()`。`AiEditorState` 新增 `zoom_seconds` / `view_start`，`ai_visible_window` 统一跟随与手动视窗；plot 注册 `on_scroll`（以鼠标横坐标为锚的指数缩放，滚轮上放大/下缩小）、`on_mouse_down/move/up`（拖动平移）、`on_prepaint`（`ai_roll_bounds`），`Shift+滚轮`/水平滚动平移；BPM 变更时同步缩放视窗。试听问题定位为 Microsoft GS Wavetable Synth 仅允许一个 `MIDI_MAPPER` 句柄（ctypes 实测第一次 midiOutOpen 0、第二次返回 4）；旧 AI 预览 Engine 暂停后仍保持 audition 持有句柄。修复：`release_ai_preview_engine` 在暂停/自然结束/修改/确认/切页时 shutdown 预览 Engine 并置空；若主试听原已开启则自动恢复；主试听开启时开 AI 预览会先关闭主试听、通过新增 `Engine::wait_until_audition_device_closed(2s)` 等 worker 真正关闭句柄。后续复现确认 80ms 固定等待在 Idle 持有试听设备时不够（WinMM 4）；改为 `State::audition_device_open` 由 worker 在 open/drop 时维护并 Condvar 通知，`Playing` 与 `Idle` 两个临时探针顺序运行均使新预览 Engine 的 `audition=true`、`audition_error=None`、`status=Playing`；临时探针已移除。`poll_ai_editor` 结束、toggle 暂停均改走统一释放。检查：`cargo check --release --lib` 与 `cargo test --release --lib` **43 passed; 0 failed**；未在界面点击验证。
- 顶部名称/转换页精简/完成页重命名（2027-01-03）：`render_tab_bar` 标签改为 `本地内容` / `联网内容` / `AI音乐转MIDI`；`Selected` 删除 `ai-reselect-song` 重新上传按钮；`Working` 删除 `LoaderCircle` 图标，保留进度条。`Ready` 新增 `ai-rename-midi` 按钮并打开 `DialogKind::RenameAiMidi` 对话框（复用 `dialog_input`，`needs_input` 包含该 kind）。`normalize_ai_midi_stem` 去后缀并验证非法字符/空名/结尾句点；`rename_ai_midi_file` 检查冲突后 `std::fs::rename`，更新 `midi_cache`、所有播放列表路径、`loaded_path`、`ai_edit.midi_path` 与 Ready 的 `midi_name` / `midi_path`，并保存配置；错误时恢复 dialog 并 Toast。新增 `ai_midi_rename_validation_strips_extension_and_rejects_bad_names`；`cargo test --release --lib` **44 passed; 0 failed**。未构建 Web 端，未做界面截图实测。
- 隐藏 AI 状态胶囊与曲目列表右键菜单（2027-01-03）：`render_ai_tab` 在 `Working | Adjusting` 不再把 `status_pill` 加入 `header_actions`，因此去掉了「分析中 N%」与「可调整草稿」标签（正文进度与底部状态仍显示）。`render_track_row` 使用 `ContextMenuExt::context_menu` 添加右侧菜单：`PopupMenuItem::new("重命名").icon(FileText)` 打开 `DialogKind::RenameTrack(index)`（复用 dialog_input，预填原文件名），`PopupMenuItem::new("删除").danger()` 调用原有 `remove_track`（仅移出当前列表）。`rename_ai_midi_file` 重构为 `rename_midi_file_by_path`，同时被 `rename_track_file` 调用：重名前检查磁盘 / midi_cache / 所有播放列表冲突；成功后更新所有播放列表路径、`config.last_file`、`loaded_path` 与已载入 `self.midi` 的 name/path、`midi_cache` 键、`ai_edit.midi_path` 和 `Ready` / `Adjusting` 的 midi name/path。`needs_input` 包含 `RenameTrack(_)`。`cargo check --release --lib`、`cargo test --release --lib` **44 passed; 0 failed**；未做界面截图实测，未构建 Web 端。
- MuScriptor 后台内存释放（2027-01-03）：根因有二：后台原设计常驻整个桌面进程生命周期；且 venv `Scripts/python.exe` 为启动器，实际解释器为其子进程。进程树探查：启动器 PID 20128（约 3MB）下有实际 Python PID 15236（初始化后 WorkingSet 约 2.5–3.4GB）；只 Stop-Process 20128 后 15236 仍存活（约 156MB 未释放模型），随后手工清理。再启动 8234 探测并用 `taskkill.exe /PID <launcher> /T /F`，启动器与实际 Python 均消失，确认整树终止有效。代码：`ManagedBackend` 增 generation/active_requests；`ensure_backend` 返回 `BackendLease`（RAII Drop -> `release_backend_generation`），同 generation 引用计数，最后请求返回即 `slot.take()` 并 `terminate_backend_child`（隐藏 taskkill /T /F + child.kill/wait）；旧后台替换、启动超时均使用该终止函数；`run` 持有 lease。`cargo check --release --lib`、`cargo test --release --lib` **44 passed; 0 failed**；未做完整界面转录端到端实测，未构建 Web 端。
- MuScriptor 本地后台：新增 `backend/muscriptor_server.py`（上游 `TranscriptionModel.load_model` + `create_app` + CORS 中间件，默认 `--model small`、`--port 8222`）、`backend/requirements.txt`（`muscriptor==0.4.0`）、`backend/README.md` 与 `scripts/start-muscriptor.ps1`（首次创建 `.venv-muscriptor`，安装 CPU `torch` / `torchaudio` 与 MuScriptor 后启动）。隔离环境实测安装成功：`muscriptor 0.4.0`、`torch 2.16.0+cpu`、`torchaudio`（CPU 构建），`muscriptor.server` 与 `beat_this` 相关节拍模块导入成功；`backend/muscriptor_server.py` 通过 Python `py_compile` 与 `--help`。用 stub model 包装上游 app 验证 `/health` 返回 200 `{"status":"ok"}`，`OPTIONS /transcribe` 的 CORS 预检返回 `access-control-allow-origin: *`。上游代码 MIT；模型权重为 Hugging Face gated 的 CC BY-NC 4.0，当前机器无 `HF_TOKEN` 且未接受许可，因此没有下载权重或运行真实推理；需用户本人接受许可并设置 `HF_TOKEN` 后运行启动脚本。最后检查：Windows/wasm `cargo check`、Node 对 `web/main.js` 的模块语法检查、全量 `cargo test`（**42 passed; 0 failed**）通过；未做端到端界面/模型推理实测。


## Release 构建

命令：

```powershell
cargo build --release
```

结果：成功，首次 Release 构建耗时约 `4m 51s`；修复文件对话框闪退后的重新构建耗时 `1m 11s`；恢复原生标题栏后的重新构建耗时 `1m 07s`；改用 GPUI Kit 官方组件后的重新构建耗时 `1m 08s`；切换浅色中性主题后的重新构建耗时 `1m 08s`；紧凑布局后的重新构建耗时 `1m 11s`；按钮统一 Medium 后的重新构建耗时 `1m 08s`；修复选择器文字裁切后的重新构建耗时 `1m 09s`；改为默认 4 通道后的重新构建耗时 `2m 29s`；音轨改为 Combobox 后的重新构建耗时 `2m 19s`；按钮加 shadow_xs 后的重新构建耗时 `2m 13s`；通道改为默认 1 个 + 添加通道后的重新构建耗时 `2m 14s`；普通按钮改为 GPUI Kit Default 样式后的重新构建耗时 `2m 36s`；目标音域改为 NumberInput 后的重新构建耗时 `2m 12s`；倍速改为 NumberInput 后的重新构建耗时 `3m 01s`；AB 改回右键 + 箭头标记后的重新构建耗时 `2m 07s`；目标音域 NumberInput 收窄后的重新构建耗时 `2m 22s`；移除曲目行阴影后的重新构建耗时 `2m 16s`；通道摘要 + 配置弹层后的重新构建耗时 `2m 18s`；配置通道改为设置图标后的重新构建耗时 `2m 15s`；通道改为单行紧凑条后的重新构建耗时 `2m 34s`；通道标签中文 + 移调 NumberInput 后的重新构建耗时 `2m 23s`；双击曲目行播放后的重新构建耗时 `2m 24s`；修复弹层穿透后的重新构建耗时 `2m 25s`；换歌重置音轨后的重新构建耗时 `2m 44s`；双击强制从头播放后的重新构建耗时 `2m 26s`；目标音域设置组美化后的重新构建耗时 `3m 10s`；倍速/移调宽度与双向箭头微调后的重新构建耗时 `2m 38s`；倍速与目标音域统一设置卡片后的重新构建耗时 `2m 38s`；去除白色设置底板后的重新构建耗时 `2m 48s`；嵌入自定义应用图标后的重新构建耗时 `3m 18s`；播放列表改为图标 Combobox 后的重新构建耗时 `1m 21s`；播放列表 Combobox 加搜索栏后的重新构建耗时 `1m 18s`；通道目标窗口改为图标 Combobox 后的重新构建耗时 `1m 23s`；通道区域 Collapsible 后的重新构建耗时 `1m 26s`；延迟补偿改为 NumberInput 后的重新构建耗时 `1m 17s`；延迟补偿恢复默认白底外观后的重新构建耗时 `1m 16s`；延迟补偿与通道按钮位置调整后的重新构建耗时 `1m 13s`；统一浅灰样式与分隔符后的重新构建耗时 `1m 30s`；音轨下拉过滤空音轨后的重新构建耗时 `2m 28s`；新增 Tabs 与联网内容后的重新构建耗时 `4m 53s`；联网结果增加已下载标记后的重新构建耗时 `1m 43s`；已下载标记统一 Button 高度后的重新构建耗时 `1m 19s`；已下载标记背景色改为 #D3F3DF 后的重新构建耗时 `1m 21s`；新增试听模式后的重新构建耗时 `1m 26s`；播放列表编号改为歌名后 Tag 后的重新构建耗时 `1m 23s`；删除图标统一为垃圾桶后的重新构建耗时 `1m 23s`；下载目标播放列表 Picker 后的重新构建耗时 `1m 25s`；同名不同 ID 误标修复后的重新构建耗时 `1m 24s`；已下载按钮点击跳转后的重新构建耗时 `1m 19s`；通道动态化与空音轨置灰后的重新构建耗时 `1m 29s`；撤销单通道半宽布局并改回整行后的重新构建耗时 `1m 26s`；曲目行播放/暂停图标与最后列表重置为默认列表后的重新构建耗时 `1m 17s`；底部工具栏与速度行位置对调后的重新构建耗时 `2m 40s`；倍速改为按钮 + Picker 菜单后的重新构建耗时 `3m 53s`；倍速按钮改用 Gauge 速度表图标后的重新构建耗时 `3m 31s`；倍速按钮前移至下一曲后并加竖分隔线后的重新构建耗时 `3m 30s`；目标音域/延迟补偿移至底部工具栏、NTP/定时下移后的重新构建耗时 `2m 32s`；目标音域改用 Slider Range 后的重新构建耗时 `2m 38s`；底部功能区改为 GroupBox 左中右三块后的重新构建耗时 `2m 52s`；通道按钮移至播放控制行、文件信息移至状态栏后的重新构建耗时 `3m 45s`；底部改为单行圆角工具栏后的重新构建耗时 `1m 25s`；音域区改为只读显示后的重新构建耗时 `1m 28s`；单音模式 / 和弦分解按钮增加图标后的重新构建耗时 `1m 28s`；恢复上一发布版布局并改用 Toggle 后的重新构建耗时 `1m 26s`；把通道 Toggle 做成底部最右端图标按钮后的重新构建耗时 `1m 26s`；定时与 NTP 互换并为最右 Toggle 加状态文字后的重新构建耗时 `1m 26s`；给最右 Toggle 文字前增加滑块图标后的重新构建耗时 `1m 27s`。Web 版接入后的 Windows 重新构建耗时 `11m 36s`；新增「AI相关内容」Tab 后的 Windows 重新构建耗时 `6m 00s`；新增 AI 音乐转 MIDI 后的 Windows 重新构建耗时 `5m 30s`；Windows 原生 AI 音乐转 MIDI 后的重新构建耗时 `11m 45s`；AI 转 MIDI 三步 Stepper 后的重新构建耗时 `7m 20s`；新增修改与调整步骤后的重新构建耗时 `7m 50s`；接入实际预览音频、S/静音与悬停淡化后的重新构建耗时 `9m 31s`；按钮提高到 Medium 后的重新构建耗时 `7m 50s`；后端切换为 MuScriptor（移除内嵌 Basic Pitch 模型）后的发布构建耗时 `7m 02s`，exe 从 41,276,928 字节降到 21,008,384 字节。 MuScriptor 源码 vendoring、自动启动后台与 large 默认后的重新构建耗时 `2m 06s`。 增加 CPU/GPU、small/medium/large Toggle 后的重新构建耗时 `2m 18s`。 提高 Toggle 选中态对比度后的重新构建耗时 `2m 19s`。 乐器颜色去重与空音轨清理后的重新构建耗时 `2m 10s`。 修正乐器配色、下一步位置、侧栏滚动、卷帘缩放平移与试听修复后的重新构建耗时 `2m 27s`。 重命名顶部标签、精简转换页、加入完成页 MIDI 重命名并改用事件驱动的 MIDI 句柄等待后的重新构建耗时 `2m 06s`。 隐藏 AI 状态胶囊、加入曲目右键重命名/删除菜单后的重新构建耗时 `2m 07s`。 MuScriptor 按请求释放整棵 Python 进程树后的重新构建耗时 `3m 00s`。 联网搜索已下载标记改为精确 MidiShow ID 匹配后的重新构建耗时 `2m 11s`。 曲目列表加入持久化绿色「AI转换」标签后的重新构建耗时 `2m 08s`。 新增顶部「设置」Tab后的重新构建耗时 `2m 07s`。 联网下载失败错误提示后的重新构建耗时 `2m 08s`；改用 GPUI Kit AlertDialog 后的重新构建耗时 `2m 03s`。 AlertDialog 居中、和弦分解按钮改为标准按钮及顶部 Tab 更名后的重新构建耗时 `2m 07s`。 全局设置增加保留 MuScriptor 后台内存 Checkbox 后的重新构建耗时 `2m 23s`。

| 项目 | 值 |
|---|---|
| 构建时间 | 2027-01-03 02:54:53 |
| 文件大小 | 21,348,864 字节 |
| SHA-256 | `85E456BEC4BFF727DC2750F74D5A542CE0343726E1EA0C5502CE0D07FE66AABE` |
| 交付路径 | `dist/GO_MIDI-Rust.exe` |

## 真实窗口冒烟验证

发布版启动参数（自动化验证环境变量均已在 README 中说明）：

```powershell
$env:GO_MIDI_NO_ELEVATE = '1'
$env:GO_MIDI_DISABLE_INPUT = '1'
$env:GO_MIDI_CONFIG_DIR = '<测试目录>'
dist\GO_MIDI-Rust.exe "dist\samples\星河练习曲.mid"
```

已验证：

- 发布版窗口成功启动（`GO_MIDI! · Rust Studio`），示例曲目被载入并显示 `00:19 / BPM 96 / 4/4`。
- 点击播放后，按钮变为「暂停」，曲目行出现「播放中」，进度条前进（见 [release-playing.png](release-playing.png)）。
- 调试构建的交互冒烟测试中，打开「加载键位」选择器并点击「燕云十六声」后，`config.ini` 中写入 `Keymap=builtin:yys`、`PitchMin=48`、`PitchMax=83`，底部当前键位名变为「燕云十六声」。
- 拖动 GPUI Kit 双滑块 AB 范围后，区间文字由「未启用」变为具体起止时间，「清除」按钮启用，引擎按该区间循环播放。
- 界面统一使用 8px 圆角矩形控件与 14px 圆角卡片；状态指示圆点保留为圆形。
- 自动化验证通过窗口消息点击的是本程序自己的窗口；关闭了实际按键注入，没有向任何游戏或其它窗口发送按键。

## 文件对话框闪退回归验证

问题原因：同步的 `rfd::FileDialog` 在 GPUI 的点击回调中打开 Windows 文件对话框，并启动嵌套消息循环；此时 GPUI 定时刷新任务再次借用 App，触发 `RefCell already borrowed`，Release 版 `panic = "abort"` 表现为点击「导入文件」即闪退。

修复：`导入文件`、`保存键位`、以及键位选择器中的「从 TXT 文件导入」全部改用 `rfd::AsyncFileDialog`，文件对话框在独立线程创建，完成后通过 GPUI 任务回到界面更新状态；不再阻塞或重入界面事件循环。

修复后验证：

- Release 版点击「导入文件」后进程保持存活，系统中弹出「选择 MIDI 文件」对话框（1200×800），stderr 无报错。
- 调试版点击「导入文件」「保存键位」以及键位选择器中的「从 TXT 文件导入」后，进程均保持存活，并分别弹出对应的系统文件对话框。
- 自动化未在系统文件对话框中替你选择/保存文件；选择完成后的 MIDI 载入逻辑由 39 项单元测试与命令行载入测试覆盖。

## 原生标题栏回归验证

问题原因：此前窗口选项写成了 `titlebar: None`，导致 Windows 原生标题栏被移除，窗口无法拖动、最小化、最大化或通过标题栏关闭。

修复：`WindowOptions.titlebar` 改为 `Some(TitlebarOptions { appears_transparent: false, .. })`，保留系统标题栏与可调整大小的边框。

修复后验证（Release 版）：

- 窗口样式为 `0x14CF0000`，包含 `WS_CAPTION` 与 `WS_THICKFRAME`，即原生标题栏、最小化/最大化/关闭按钮和可拖动缩放边框。
- 使用 `PrintWindow` 截取的 `docs/preview.png` 中可见「GO_MIDI! · Rust Studio」标题栏及右上角窗口按钮。

## GPUI Kit 组件化重构验证

界面中不再包含自绘控件：`src/app/render.rs` 中已无 `canvas(...)`、`paint_quad`、`on_prepaint` 调用。

- 播放控制、导入/导出、新建/重命名、通道启用与「自动」切换、窗口/音轨选择按钮、键位/重置、NTP、定时、管理员入口、选择器选项均使用 GPUI Kit `Button`。
- 搜索框、重命名/新建输入框、定时输入框使用 GPUI Kit `Input`。
- 播放进度与 AB 循环区间使用 GPUI Kit `Slider`（后者为双滑块范围值）；播放线程前进时通过 `SliderState::set_value` 同步进度，拖动时通过 `SliderEvent` 跳转。
- 通道启用和自动移调通过 `Button::primary()` 表现选中状态；滑条颜色通过 `Theme.tokens.slider_bar / slider_thumb` 主题令牌配置，而不是逐像素绘制。
- 调试版真实窗口验证：点击「播放」后时间与滑块前进、按钮显示暂停；拖动 AB 双滑块右侧手柄后，区间文字变为起止时间并启用「清除」按钮，引擎设置对应循环区间。
- AB 交互由原来的进度条右键自绘标记改为 GPUI Kit 双滑块范围控件；README 与状态栏提示已同步更新。

## 浅色中性主题验证

- GPUI Kit 主题切换为 `ThemeMode::Light`；页面背景为近白灰色，卡片/输入框为白色，边框为浅灰，正文为深灰。
- 移除了全部紫色主题：主按钮、启用状态按钮和滑块改为近黑/深灰；默认按钮为浅灰底深灰字；对话框与选择器面板为白底，遮罩为浅黑半透明。
- 状态色仅保留低饱和提示：播放中用浅绿底深绿字、F12 占用用浅黄底深棕字、危险操作用浅红底深红字。
- 在 Release 版真实窗口中验证：界面中未发现紫色残留，点击「播放」后按钮/进度滑块/「播放中」徽标显示正常；调试版截图验证了新建播放列表对话框的白底浅遮罩样式。
- 当前预览图 `docs/preview.png`、`docs/release-playing.png` 均为浅色主题 Release 版实拍。

## 紧凑布局验证

- 默认窗口从 1280×840 收紧为 1080×720；最小窗口从 1120×720 调整为 1000×640。
- 主区域间距、播放列表框、播放控制、进度行、AB 行、倍速行、通道卡片和底栏均压缩高度；通道卡片高度从 92px 降到 70px，并将「自动」按钮移到第一行与「通道 N」并排，为窗口/音轨按钮留出足够宽度。
- 配置格式升级到 v3：旧 FormatVersion=2 配置中的 1280×840 窗口值会迁移为 1080×720，其它用户设置保留；新配置默认使用紧凑尺寸。
- 截图验证：默认 1080×720 的 `PrintWindow` 输出为 1642×1136（含原生标题栏与边框），8 个通道与底栏完整可见；1000×640 最小尺寸截图输出 1522×1016，所有控件仍完整显示。
- 兼容性验证：用 `FormatVersion=2, WindowWidth=1280, WindowHeight=840` 的旧配置启动，窗口实际以 1080×720 打开。

## 按钮 Medium 尺寸验证

- 界面中全部 36 处 `Button` 尺寸（含图标按钮、对话框按钮、选择器行按钮）统一改为 `with_size(Size::Medium)`，即 GPUI Kit 默认的中号 32px 高。
- 字号与内边距由 GPUI Kit 的 `Button` 组件按 Medium 尺寸统一处理，不再逐个手调。
- 相应把顶部操作行、播放控制、AB 行、倍速行、通道卡片的行高调到 32px，通道卡片高度调到 84px，底栏/状态栏高度调到 32px，避免中号按钮被裁切。
- 截图验证：默认 1080×720 下中号按钮完整显示，8 通道和底栏正常；最小 1000×640 下所有控件仍完整可见，自动换行/裁切未出现。

## 选择器文字裁切修复

问题原因：选择器选项行改成 GPUI Kit `Button` 后，使用 Medium 默认高度 32px；但每个选项包含标题与副标题两行文字，超出按钮内容区后被 `overflow_hidden` 裁切，窗口选择器里只剩文字上半部分。

修复：为窗口「未选择」、窗口列表、音轨「全部音轨」、音轨列表、播放列表、键位方案、导入 TXT 共 7 类选项按钮显式设置 `.h(px(58.))`，保留 `p_3()` 内边距，标题和副标题两行都有足够高度。

验证：调试版与 Release 版真实窗口打开「选择目标窗口」后，所有窗口选项的标题、进程名和 PID 均完整显示；搜索框、选中高亮、勾选图标和「取消」按钮正常（Release 截图见 [preview-window-picker.png](preview-window-picker.png)）。其余选择器共用同一行高设定并已编译通过。

## 四通道布局验证（历史）

- `CHANNEL_COUNT` 从 8 调整为 4；配置默认通道、规划器、播放引擎和界面共用该常量，因此默认只有 4 个通道参与规划/演奏，不会出现隐藏通道仍在发声的问题。
- 首屏通道区从 4 列 × 2 行改为 4 列 × 1 行；默认仍只启用通道 1，其余 3 个通道为禁用状态。
- 默认窗口高度进一步从 720 收紧到 **660**，最小窗口从 1000×640 调整为 **1000×600**；配置格式升级到 v4，旧配置的默认窗口尺寸会迁移到新的 1080×660，旧配置中第 5–8 通道在读入时截断，其余设置保留。
- 截图验证：默认窗口 `PrintWindow` 输出为 1642×1046（含原生标题栏与边框），4 个通道一行显示，列表、AB 控件、底栏与状态栏完整可见。
- 单元测试（含默认通道数断言）共 39 项全部通过。

## 音轨选择改为 Combobox

- 移除了通道卡片音轨按钮打开居中二级选择器的路径；每个通道改为一个 GPUI Kit `ComboboxState<SearchableVec<String>>` 实体，并直接渲染 `Combobox` 触发器。
- Combobox 选项固定第一项「全部音轨」，其后按当前 MIDI 列出 `音轨号 · 名称（音符数）`；MIDI 载入/卸载后由轮询任务刷新选项，程序性选择变化不会触发反馈循环。
- 选中某个选项后通过 `ComboboxEvent::Change` 调用既有 `choose_track`，更新通道配置、重新应用规划并写入 `Track=1` 等配置值。
- 真实窗口验证（调试版与 Release 均验证）：点击通道 1 音轨下拉后，列表锚定在触发器下方直接展开，不再出现居中遮罩菜单（见 [preview-track-combobox.png](preview-track-combobox.png)）；选择「02 · 主旋律」后下拉关闭，触发器显示所选音轨，状态栏提示「通道 1 已选择音轨 2」，配置文件写入 `Track=1`。
- 其余 3 个通道使用相同的 Combobox 结构；未选择时为「全部音轨」。

## 按钮阴影

- 所有 GPUI Kit `Button` 构建链统一追加 `.shadow_xs()`：包括主操作按钮、图标按钮、通道按钮、Combobox 外部的选择/操作按钮、对话框按钮、状态栏按钮与选择器行按钮；`round_button` 辅助函数同样适用。
- 阴影使用 GPUI Kit / GPUI 的主题化阴影样式（`shadow_xs`），不是 canvas 自绘或额外叠加图形。浅色主题下呈现为按钮下方非常轻的投影，不改变按钮圆角、Medium 尺寸与文字样式。
- 调试版截图验证：播放控制、导入/新建/删除、通道卡片按钮与底栏按钮均出现一致的轻阴影；界面布局与文字未受阴影影响。
- 该改动只涉及渲染样式，39 项单元测试全部通过。

## 通道默认 1 个 + 右侧「添加通道」（历史）

- 通道最大容量 `CHANNEL_COUNT` 恢复为原版的 **8**；新增持久化字段 `ChannelCount`，默认值为 **1**，只显示通道 1，其余隐藏通道被强制禁用并静音。
- 通道区采用 4 列等宽槽位：默认显示 1 个通道卡片，其右侧紧邻 GPUI Kit 中号的「添加通道」按钮（带 Plus 图标和 `shadow_xs`）；每点击一次 `add_channel` 让 `channel_count + 1`，新增通道默认未启用，按钮依次右移，一行满 4 个后换到下一行，达到 8 个后不再显示添加按钮。
- 送入播放引擎的通道使用 `effective_channels()`：只启用当前可见范围内的通道，避免只隐藏界面但后台仍演奏。通道数量与新增通道的状态通过 `config.ini` 的 `ChannelCount` 持久化。
- 真实窗口调试验证：初始配置 `ChannelCount=1`，仅显示通道 1，右侧「添加通道」按钮（见 [preview-channel-add.png](preview-channel-add.png)）；连续点击后分别变为 2、3、4 个通道，右侧按钮跟随移动，第 5 个槽位换行；`config.ini` 写入 `ChannelCount=4`，新增通道 2–4 的 `Enabled=0`，状态栏提示「已添加通道 4」。Release 版也验证了默认 1 个通道与点击后 `ChannelCount=2`。
- 39 项单元测试全部通过（默认通道数断言更新为 8 个配置槽位且 `channel_count == 1`）。

## GPUI Kit Default 按钮样式

- 参考 GPUI Component 的默认按钮示例，普通按钮改为白底、浅灰细边框、深灰文字、圆角矩形与轻阴影。
- 原因修正：GPUI Kit 的 `Default` 按钮边框取自 `theme.colors.input`；此前把 `input` 设成白色导致边框不可见，按钮只剩浅灰填充。现在按组件语义把 `theme.colors.input` 设为浅灰边框色，并把 `button` 设为白色、`button_hover` 设为浅灰、`button_active` 保持更浅的灰。没有对按钮逐个手写颜色。
- 主操作按钮（播放、已启用通道/自动移调、定时确认、对话框确认）继续使用 GPUI Kit 的 `Primary` 黑底白字样式；危险操作保持 Danger 样式。
- 真实窗口截图验证：导入、新建/删除、上一曲/下一曲、模式、单音、添加通道、键位、NTP、定时等默认按钮呈现白底细边框轻阴影，和组件库默认示例一致；搜索输入框也恢复了可见的浅灰边框。

## 目标音域改为 GPUI Kit NumberInput

- 「目标音域」原来的两组自建减/数值/加控件改为两个 GPUI Kit `NumberInput` 组件，分别绑定 `pitch_min_input` 与 `pitch_max_input`（`InputState` 配置 `min/max/step=1.0`）。
- 样式参照 GPUI Component 的自定义 NumberInput 示例：`.with_size(Size::Medium)`、`.appearance(false)`，外层使用浅灰圆角背景（`SURFACE_3` + 8px 圆角），组件自带的减号/加号按钮位于两端、数值居中。
- 输入与步进事件（`InputEvent::Change`）会更新 `config.pitch_min/max`、调用引擎 `set_options` 并写入 `config.ini`；最小值上限随最大值收紧，最大值下限随最小值收紧，始终保持 `min ≤ max`。按 Enter 会把越界文本规范回当前配置值。
- 切换 FF14 / 燕云十六声键位预设时调用 `sync_pitch_inputs` 把新音域（48–84 / 48–83）写回两个 NumberInput，并同步其输入边界。
- 调试版与 Release 版真实窗口验证：默认显示浅灰条 `− 48 +` 与 `− 84 +`；点击最小值加号后显示并保存为 49（`PitchMin=49`、`PitchMax=84`）；39 项单元测试通过。

## 倍速改为 GPUI Kit NumberInput

- 「倍速」原来的减/数值按钮/加三段控件改为一个 GPUI Kit `NumberInput`，绑定新的 `speed_input`（`InputState` 范围 0.1–100.0、step 0.1、默认值按一位小数显示）。
- 与目标音域相同的样式：`with_size(Size::Medium)`、`.appearance(false)`、浅灰圆角背景（`SURFACE_3` + 8px 圆角），组件内建减号/居中数值/加号。
- `InputEvent::Change` 时把输入值四舍五入到 0.1 并夹取到 0.1–100.0，更新 `config.speed`、调用 `engine.set_speed` 并写入配置；Enter 会把显示格式规范为一位小数。原有点击数值复位到 1.0 的按钮被 NumberInput 取代（可直接输入 1.0）。
- 调试版与 Release 版真实窗口验证：默认显示倍速条 `− 1.0 +`（上方旧控件已移除）；点击加号后显示 1.1，`config.ini` 写入 `Speed=1.1`，与播放引擎速度同步。

## AB 循环恢复为右键 + 箭头标记

- 删除了进度条下方独立的「AB 循环」行、双滑块 `ab_slider` 界面与「清除」按钮；原 AB 双滑块渲染函数已移除。
- 进度条仍使用 GPUI Kit `Slider` 负责左键拖动与进度显示；外层进度区域注册右键事件（`on_mouse_down/on_mouse_move/on_mouse_up` 的 Right 分支）复用原有 `on_roll_mouse_*` 逻辑：
  1. 第一次右键设置 A，红色 ▼ 箭头标记在进度条上方；
  2. 第二次右键设置 B，自动按时间先后排序，两个箭头之间显示浅黄色循环区域，并立即从 A 点开始循环播放；
  3. 已有 A/B 时右键按住 A/B 箭头附近可拖动调整；
  4. 第三次在远离箭头处右键清除循环点。
- 箭头使用绝对定位的红色/绿色 ▼ 字符与浅黄色区间覆盖层表示，不改变进度 Slider 的组件本身。
- 真实窗口验证（调试版与 Release 版）：右键约 00:04 和 00:09 两处后，进度条上方出现红色 ▼（A）与绿色 ▼（B），中间显示浅黄色区域，播放从约 00:04 循环到 00:09，状态栏提示「AB 循环已开启: 00:04 → 00:09」；随后在远处第三次右键，箭头与高亮消失，状态栏提示「已清除 AB 循环点」。
- 39 项单元测试全部通过。

## 目标音域 NumberInput 宽度收紧

- 目标音域的最小/最大 `NumberInput` 外层宽度从 132px 缩小为 **100px**；倍速 NumberInput 保持 132px。
- 100px 内仍保留组件自带 32px 宽的减号/加号按钮和居中的数字输入区；用 `PitchMin=124`、`PitchMax=126` 的三位数配置在真实窗口验证，两个 NumberInput 的 `− 124 +` 与 `− 126 +` 均完整显示，没有文字裁切或控件溢出。
- 39 项单元测试通过。

## 曲目列表行阴影移除

- 移除了曲目行文字选择按钮（`track-select`）上的 `.shadow_xs()`；该按钮现为纯 `ghost` 样式，不再在歌曲标题/路径区域产生浅灰背景阴影框。
- 普通按钮、图标按钮、对话框与选择器的 `shadow_xs` 不受影响。
- 真实窗口调试截图确认：曲目行只保留整行的选中底色与细边框，文字区域不再出现额外的阴影矩形。
- 39 项单元测试全部通过。

## 通道映射摘要 + 配置弹层布局（历史）

- 主界面移除了全部通道卡片行和「添加通道」按钮，改为一行 `render_channels_summary`：
  - 左侧标签「通道映射:」；
  - 仅列出 `enabled == true` 的通道，每个显示为 GPUI Kit 默认样式摘要按钮，例如「Ch1 前台窗口 · 全部音轨」「Ch2 前台窗口 · 全部音轨」（窗口名和音轨名来自通道配置，过长会截断）；
  - 右侧是带 Plus 图标的「配置通道 (N)」按钮，`N = CHANNEL_COUNT - 已启用数量`。
- 点击任意摘要按钮或「配置通道 (N)」打开 `render_channel_config_overlay` 弹层：720×520 的白色卡片、浅色遮罩，内部 2 列 × 4 行展示全部 8 个通道的 `render_channel_card`（启用、自动、窗口、移调、音轨 Combobox）；顶部有说明与关闭按钮，底部显示已启用数量。
- 移除了旧的 `channel_count` 配置字段与“隐藏通道强制静音”逻辑；通道完全按 `enabled` 状态生效，因此可在弹层中启用/停用任意 8 个通道，主界面摘要与引擎配置即时同步，禁用通道不会发声。
- 真实窗口调试验证：默认摘要显示「Ch1 前台窗口 · 全部音轨」+「配置通道 (7)」；打开弹层可见 8 个通道卡片；在弹层启用通道 2 后配置写入 `Enabled=1`；重启后摘要显示 Ch1、Ch2 两个按钮及「配置通道 (6)」。
- 39 项单元测试全部通过。

## 配置通道按钮改为设置图标（历史）

- 主界面摘要条右侧的「+ 配置通道 (N)」文字按钮替换为仅图标按钮：GPUI Kit `Button`（Medium、Default 样式、`shadow_xs`）+ `IconName::Settings`，不显示文字或未启用数量。
- 保留无障碍与提示：`accessibility_label("配置通道")`；鼠标停留 tooltip 显示「配置通道（N 个未启用）」；点击仍调用 `open_channel_config` 打开原来的通道配置弹层，功能不变。
- 调试版真实窗口验证：摘要显示为「通道映射: [Ch1 前台窗口 · 全部音轨] [齿轮图标按钮]」，点击齿轮按钮正常打开 8 通道配置弹层；文字按钮完全移除。
- 39 项单元测试通过。

## 通道改为主界面单行紧凑条

- 移除了通道映射摘要行、齿轮设置按钮和 `render_channel_config_overlay` 二级配置弹层；主界面直接显示全部 8 个通道。
- 新布局为 **2 列 × 4 行**，每个通道压成一个 **36px 高的单行紧凑条**，顺序为：`ChN`（启用/停用 Button）→`自动`（自动移调 Button）→窗口选择 Button（flex 填充）→`− 数值 +` 手动移调→音轨 Combobox（108px 宽）。
- 原 2 列宽度在 1080 窗口下每列约 520px，能完整容纳所有控件及文字；若强行 4 列单行，每列仅约 250px，无法同时保留 Medium 按钮与可读的文字/Select，因此采用 2 列 × 4 行。8 条总高 168px，相比此前两行卡片布局的 8×84px 明显更紧凑。
- 通道启用状态仍由 `config.channels[i].enabled` 决定；点击 `ChN` 切换并立即同步引擎和配置，删除 `channel_count` 字段后不再存在隐藏通道逻辑。
- 音轨 Combobox 原位下拉、窗口选择器、移调按钮与自动移调按钮逻辑保持不变。
- 调试版真实窗口截图验证：默认配置下 8 个单行通道条全部显示，Ch1 为启用状态；界面无二级通道配置菜单。
- 39 项单元测试全部通过。

## 通道条标签、自动按钮与移调 NumberInput

- 通道启用按钮文字由 `ChN` 改为中文 `通道N`（通道1–通道8）。
- 从每个通道条中移除了「自动」按钮（`auto_button` 及其 child 代码删除）；`AutoTranspose` 配置字段仍保留，默认 `1`，可以在 `config.ini` 中手动设置；槽位空间释放给移调控件和窗口选择。
- 手动移调由原来的自建 [−][数值][+] 三段控件改成 GPUI Kit `NumberInput`，绑定 8 个新的 `transpose_inputs`（每个为 `Entity<InputState>`，min=-24、max=24、step=1、默认值来自对应通道的 `transpose`）。
- 样式与倍速/目标音域一致：`with_size(Size::Medium)`、`.appearance(false)`、`SURFACE_3` 浅灰底、8px 圆角，宽 104px；内建减号/加号按钮与居中数值。
- 输入/步进事件（`InputEvent::Change`）会解析并夹取到 −24…+24，写回 `config.channels[i].transpose`，调用 `apply_channels` 重新规划并保存；按 Enter 会把越界或非规范文本还原为当前配置值。
- 调试版真实窗口验证：通道条显示「通道1」…「通道8」，无任何「自动」按钮；通道 1 的移调为灰底圆角 NumberInput `− 0 +`，点击加号后配置文件写入 `Transpose=1`，其他通道控制正常。
- 39 项单元测试全部通过。

## 双击曲目行开始播放

- 曲目行选择按钮（`track-select`）的 `on_click` 读取 GPUI `ClickEvent::click_count()`：单击（count=1）调用原有 `click_track_row` 只载入/选中；双击（count≥2）调用 `play_track_row`，确保该曲目已载入后从头执行 `engine.play()` 并显示「正在播放」提示。
- 行内 `▶` 按钮、左侧拖拽把手、删除按钮与拖拽排序逻辑不变；双击区域是曲目标题/路径所在的行选择按钮。
- 调试版与 Release 版真实窗口验证：通过两次连续窗口点击模拟双击；随后曲目行徽标变为「播放中」、播放控制按钮变为「暂停」，进度条与时间前进到 00:03，状态栏显示「正在播放 · 星河练习曲」。
- 39 项单元测试通过。

## 弹层遮罩拦截指针事件

- 问题：播放列表、窗口、键位选择器和文本对话框的全屏遮罩只是绝对定位布局元素，没有可拦截鼠标的 hitbox；弹层打开后，鼠标仍能作用到被遮住的背景控件（悬停/点击/滚轮）。
- 修复：为两类自定义弹层（`render_picker_overlay` 与 `render_dialog_overlay`）的遮罩根节点分别添加唯一 id（`picker-backdrop` / `dialog-backdrop`）并调用 GPUI 的 `.occlude()`，遮罩覆盖全窗口后阻止鼠标命中落到背后的元素；弹层内部按钮与列表仍可正常交互。
- 真实窗口验证：打开「切换播放列表」弹层后，在没有点击弹层内控件的情况下，尝试点击背景中被遮住的倍速 `+` 按钮；倍速配置保持 `Speed=1` 不变，弹层仍然保持打开。弹层右上角关闭按钮仍可正常点击关闭。
- 39 项单元测试全部通过。

## 换歌时重置所有通道音轨为「全部音轨」

- 在 `load_track` 真正加载另一首曲目的分支中，遍历全部 8 个 `config.channels`，对 `channel.track` 执行 `take()`：只要任一通道原来是 `Some(track_index)`，就变为 `None`（全部音轨），标记 `channels_changed` 并调用 `engine.set_channels` 重新规划；后续无条件 `save_config` 写回 `Track=-1`。
- 现有 `sync_track_combos` 在下一轮轮询中把 8 个音轨 Combobox 的选中值同步为「全部音轨」，因此界面、引擎与配置三处一致；同时保留原有的曲目其他设置（启用状态、窗口、移调、自动移调）。
- 同一首曲目重复双击/播放时，`load_track` 的早返回分支保持当前音轨选择，不会误重置；只有真正换歌才重置。
- 调试版真实窗口验证：测试配置预先设定通道 1 `Track=1`、播放列表两首歌曲且无已载入曲目；双击载入《星河练习曲》后，状态变为「播放中」，通道 1 音轨 Combobox 显示「全部音轨」，`config.ini` 中的 `Track` 从 `1` 重置为 `-1`（其余 7 个通道保持 `-1`）。
- 39 项单元测试通过。

## 双击曲目强制从头播放

- 双击分支由调用 `play_track_row` 改为调用新的 `restart_track_row`；新增 `Engine::play_from_start()`：在加锁状态中清空 schedule、将 `current_time` 置 0、设置 `seek_requested` 与 `release_pending`、状态设为 Playing 并唤醒播放线程。
- 与旧流程的区别：原先同一首暂停后双击会在 `Engine::play()` 的 Paused 分支从当前位置继续，或 Idle 时可能先跳到 AB 的 A 点；现在 `play_from_start` 不经过该判断，无条件从 0 开始。不会清除 AB 点，播放经过 B 点后仍按原区间循环。
- 双击仍会经过 `restart_track_row` 的 `load_track`：若曲目未载入则加载（并遵循换歌重置音轨），然后强制归零并播放；同一首重复双击也始终回到 00:00。单击行仍只载入不播放；行内 `▶` 按钮与主播放/暂停按钮的行为不变（保留普通播放/继续逻辑）。
- 调试版真实窗口验证：双击曲目播放约 3 秒后（进度约 00:03、状态播放中），再次双击同一条目；截图显示进度回到 00:01（随后继续前进），状态仍为「播放中」，状态栏提示「从头播放 · 星河练习曲」。
- 39 项单元测试通过。

## 目标音域设置组美化

- 将「目标音域」从散落在行内的「标签 + 两个 NumberInput + 破折号」改成一个整体控制组：外层是带 `SURFACE` 白底、`BORDER` 细边框、`shadow_xs` 轻阴影的圆角矩形（8px 圆角，高 34px，左右内边距 12/8px）。
- 组内从左到右为：半粗体「目标音域」标签、最小值 `NumberInput`（100px）、`IconName::ArrowRight` 箭头（以箭头代替原来的破折号表达音域范围）、最大值 `NumberInput`（100px）。两个 NumberInput 仍是中等尺寸、无边框外观加浅灰圆角背景。
- 仍保留原有输入范围校验、min ≤ max、配置保存与 NumberInput 步进能力；倍速 NumberInput 不在此组内，保持原样。
- 调试版真实窗口截图验证：设定组显示为统一的白底细边框卡片，标签、两个浅灰 NumberInput 与箭头排列居中，与周围控件间距协调，无挤压或裁切。
- 39 项单元测试通过。

## 倍速宽度、双向箭头与通道移调宽度微调

- 倍速 NumberInput 外层宽度从 132px 收窄为 **108px**；实测最大显示值 `100.0` 可在含两个步进按钮的灰底圆角条内完整显示。
- 目标音域设置组中间的单向箭头 `IconName::ArrowRight` 替换为文本 **`↔`**（双向箭头），颜色 `FAINT`，保持相同间距和居中排布。
- 通道移调 NumberInput 外层宽度从 104px 收窄为 **96px**。尝试 88px 时 `-24` 的末位会被裁切，因此最终选用 96px；用 `Transpose=-24` 配置在真实窗口验证时，`− -24 +` 的三位数值完整可读。
- 改动只涉及尺寸与箭头符号，不改变倍速/音域的输入逻辑或通道移调的 −24…+24 配置同步。
- 39 项单元测试通过。

## 倍速与目标音域使用统一设置卡片

- 倍速控件从「裸标签 + NumberInput」改成与目标音域同一套设置卡片：`h_flex` 高 34px，白底 `SURFACE`、1px `BORDER` 边框、`shadow_xs` 轻阴影、8px 圆角、左侧 12px/右侧 8px 内边距。
- 速标签使用与目标音域完全相同的字体：`text_size 11`、`FontWeight::SEMIBOLD`、`TEXT_SOFT`；组内 NumberInput 保持 108px 宽和浅灰 `SURFACE_3` 圆角背景。
- 移除了两张卡片之间原来的竖分隔线，改用一个 4px 空白间隔 + 原有 8px gap，形成一对整齐的设置卡片。
- 调试版真实窗口截图验证：倍速、目标音域两张白底细边框轻阴影卡片并排，标签字形/颜色/位置一致；布局无裁切，原有输入逻辑不变。
- 39 项单元测试通过。

## 去除倍速与目标音域的白色底板

- 从 `render_speed_pitch_row` 的两组控件中移除了组级 `pl_3`/`pr_2` 内边距、`rounded(px(CONTROL_RADIUS))`、`bg(col(SURFACE))`、`border_1`/`border_color(BORDER)`、`shadow_xs` 共 14 行样式（2 组 × 7）。
- 保留 `h_flex` 对齐、34px 行高、8px 间距、4px 组间间隔、11px 半粗体 `TEXT_SOFT` 标签、108px 倍速 NumberInput、两个 100px 音域 NumberInput 及其浅灰圆角背景与 `↔` 双向箭头。
- 调试版真实窗口截图验证：倍速与目标音域两组控件直接位于页面浅色底上，不再显示白色背景板、边框或投影；组内控件排布不变，无裁切或错位。
- 39 项单元测试通过。

## 应用图标改为用户提供的音符声波图

- 从用户附件的 1536×1536 JPEG 中裁出深蓝圆角方形（中心裁剪 1216×1216），用亮度阈值生成图标区域、对角落背景做 flood-fill 后转成透明 alpha，保留内部白色音符与青绿色声波并去除外围白底与投影。
- 生成 `app.ico`：包含 16×16、24×24、32×32、48×48、64×64、128×128、256×256 七个 RGBA 尺寸；同时生成 `assets/app-icon-256.png` 作为预览资源。
- 新增 `build.rs`（`embed-resource = "3.0"` build-dependency）与 `app.rc`（`1 ICON "app.ico"`），将图标资源以 ID 1 编译进可执行文件；GPUI Windows 平台加载模块资源 ID 1 作为窗口类图标，因此标题栏与任务栏使用新图标。
- 调试版与 Release 版真实窗口截图验证：标题栏左上角已从默认方块图标变为新的深蓝圆角音符声波图标；从 Release exe 用 `ExtractAssociatedIcon` 提取出的 32×32 图标同样是该音符声波图。
- 39 项单元测试通过。

## 播放列表改为带图标的 Combobox

- 移除顶部原来打开「切换播放列表」弹窗的宽 `Button`，改为 GPUI Kit `Combobox` 原位下拉，状态为 `Entity<ComboboxState<SearchableVec<PlaylistComboItem>>>`。
- 新增 `PlaylistComboItem`（实现 `SearchableListItem`）：每项包含 `usize` 列表索引、列表名称、曲目数量；下拉行显示 `IconName::Folder` 15px 图标 + 列表名 + 右侧「N 首」，选中项仍由组件自动显示对勾。
- 触发条用 `render_trigger` 自定义：显示 `IconName::FolderOpen` 图标 + 当前列表名 + 曲目数量；保留组件自身右侧的下拉箭头、焦点描边与点击展开逻辑。菜单宽 380px、最大高 260px。
- `playlist_combo` 订阅 `ComboboxEvent<SearchableVec<PlaylistComboItem>>::Change`：通过 `cx.subscribe_in` 取到 `Window`，选择有效且不同的列表索引后调用既有 `switch_playlist`（保存配置、清空搜索、更新选中项）并同步 Combobox 选中值。
- `sync_playlist_combo` 在启动初始化和 33ms 轮询中同步：当列表名称/数量快照变化时 `set_items`，当前列表索引变化时 `set_selected_values`；新建、删除、重命名和导入曲目后下拉列表也会更新。原 `PickerKind::Playlist` 弹窗分支保留为未使用代码，界面不再可触发。
- 调试版真实窗口验证：初始触发条显示文件夹图标「默认列表 · 1 首」；点击后原位展开下拉，行内均有文件夹图标、列表名与数量、当前项对勾；测试配置加入第二个「备用列表」后选择它，`config.ini` 的 `CurrentIndex` 从 0 变为 1，触发条与曲目列表都切换到备用列表。
- 39 项单元测试通过。

## 播放列表 Combobox 增加搜索栏

- 创建 `playlist_combo` 时链式调用 `ComboboxState::searchable(true)`；渲染时设置 `search_placeholder("搜索播放列表…")`。GPUI Kit 会在下拉面板顶部渲染带搜索图标的输入框、清空按钮，并自动聚焦。
- 搜索使用 `PlaylistComboItem` 的默认 `SearchableListItem::matches`（对 `title()` 做大小写不敏感的子串匹配），过滤时保留每行的文件夹图标、列表名、曲目数量与勾选状态。
- 调试版真实窗口验证：展开播放列表下拉后顶部出现「搜索播放列表…」搜索栏；输入「备用」后只显示「备用列表」一行（完整显示文件夹图标与数量），搜索框内显示查询文本 `备用` 与清除按钮；原有的 Combobox 选择逻辑未改变。
- 39 项单元测试通过。

## 通道目标窗口改为带图标与搜索栏的 Combobox

- 为 8 个通道各新增一个可搜索的 GPUI Kit `Combobox`（`window_combos` 状态类型为 `Vec<Entity<ComboboxState<SearchableVec<WindowComboItem>>>>`，创建时 `.searchable(true)`），替换原先点击打开弹层的窗口选择 `Button`。
- 新增 `WindowComboItem`（实现 `SearchableListItem`，Value 为 String key）：
  - 首项固定为「未选择」，副标题「前台窗口（SendInput）」，`IconName::Globe`；
  - 枚举窗口项：`IconName::Frame` 图标 + 窗口标题（空标题回退到进程名）+ 第二行 `process · PID n`；
  - 已绑定但当前枚举不到窗口时，额外提供 `title（等待恢复）` 的 pending 项（同样带 Frame 图标与进程信息）。
  - 自定义 `matches()` 同时匹配标题、进程名和 PID。
- 触发条通过 `render_trigger` 自定义：显示当前项的图标 + 标题，由组件负责尾部下拉箭头、焦点描边和搜索栏；菜单宽 420px、最大高 300px，并启用 `variable_item_height(true)` 以容纳两行窗口信息。
- 选择事件 `ComboboxEvent::Change` 解析 key：`none` 调用 `choose_window(index, None)` 恢复前台窗口；找到当前窗口枚举中的 `WindowInfo` 后调用既有 `choose_window(index, Some(&window))`，继续沿用 `apply_channels` 的引擎同步/配置保存以及原有的窗口自动重连。
- `sync_window_combos` 在启动与 33ms 轮询中对比快照：窗口列表/进程信息/等待恢复状态变化时刷新 8 个 ComboBox 的选项；`resolved_window` 或 pending key 变化时同步选中项。启动、窗口每 3 秒重扫后均保持一致。
- 调试版真实窗口验证：点击「通道1」的窗口 Combobox 原位展开，顶部显示「搜索窗口标题、进程或 PID…」搜索栏，下面每项有图标、窗口标题、进程与 PID，当前项「未选择」带对勾；输入 `Arke` 后只保留 `dist - Arke`（图标 + `arke-0.15.0.exe · PID 23440`）；点击该项后触发条显示图标与 `dist - Arke`，`config.ini` 写入 `WindowTitle=dist - Arke`、`WindowPID=23440`，状态栏提示「通道 1 已指向：dist - Arke」。
- 39 项单元测试通过。

## 通道区域改为可折叠 Collapsible

- 新增状态 `channels_expanded: bool`，初始化为 `false`（默认折叠）。`render_root` 中用 GPUI Kit `gpui_kit::component::collapsible::Collapsible` 包裹通道区域：`Collapsible::new().motion_id("channels-collapsible").open(self.channels_expanded).content(self.render_channel_bars(cx))`。
- 在倍速/目标音域行的目标音域组合之后、右侧文件名之前，新增 `channels-toggle` 按钮（GPUI Kit `Button`，`Size::Medium`、`shadow_xs`）：折叠时显示 `ChevronDown` + 「展开通道」，tooltip「展开通道设置」；展开后显示 `ChevronUp` + 「收起通道」，tooltip「收起通道设置」。点击只切换 `channels_expanded` 并 `cx.notify()`。
- `Collapsible` 使用 `motion_id` 做展开/收起动画；折叠时隐藏全部 8 个通道条，展开后恢复 2 列 × 4 行；折叠后曲目列表区域因 `flex_1` 自动占用多出的高度。
- 调试版真实窗口验证：启动默认显示折叠态（倍速/目标音域右侧为「展开通道」，下方无通道条，曲目列表占据大块空白）；第一次点击按钮后显示 8 个通道条，按钮变为「收起通道」；再次点击后通道条全部隐藏、按钮回到「展开通道」。
- 39 项单元测试通过。

## 延迟补偿改为 NumberInput 风格

- 状态栏右侧的延迟补偿从「小号文字标签 + 两个自建图标 Button + 独立数值」改为与目标音域一致的风格：11px 半粗体 `TEXT_SOFT`「延迟补偿」标签 + 108px 宽、`Size::Medium`、`appearance(false)`、`SURFACE_3` 浅灰底、8px 圆角的 GPUI Kit `NumberInput`，右侧保留小号 `ms` 单位文本。
- 新增 `latency_input: Entity<InputState>`：min 0、max 60000、step 10、默认值为 `config.latency_comp_ms`。订阅 `InputEvent::Change` 解析并夹取整数毫秒后写回 `config.latency_comp_ms` 并保存；`PressEnter` 会把文本规范化回配置值。原 `adjust_latency` 方法保留但界面不再调用。
- 原有延迟补偿语义不变：仅影响定时播放，生效方式仍按配置值提前触发。
- 调试版真实窗口验证：状态栏右侧显示「延迟补偿 [− 0 +] ms」，标签字体/颜色与目标音域一致；点击 NumberInput 加号后显示值变为 30，`config.ini` 中 `LatencyCompMs=30`；BPM、管理员入口等相邻元素未被裁切或挤占。
- 39 项单元测试通过。

## 延迟补偿 NumberInput 恢复默认白底边框外观

- 仅修改状态栏的延迟补偿 `NumberInput`：移除 `.appearance(false)` 与 `.bg(col(SURFACE_3))`，恢复 GPUI Kit 默认外观（白底、`theme.colors.input` 细边框、8px 圆角），两端为组件的 − / + 步进按钮，中间数值居中，右侧保留 `ms` 单位文本。
- 倍速、目标音域、通道移调等其它 NumberInput 的 `.appearance(false)` + `SURFACE_3` 浅灰外观未改动；延迟补偿仍为 108px 宽、标签 11px 半粗体、步进 10 ms、范围 0–60000。
- 调试版真实窗口截图验证：状态栏右侧显示白底细边框的「延迟补偿 [− 0 +] ms」长条，− 位于左端、数值居中、+ 位于右端，与相邻 BPM / 管理员入口的间距正常。
- 39 项单元测试通过。

## 延迟补偿与通道按钮位置调整

- `render_speed_pitch_row` 的顺序改为：倍速 → 目标音域 → 延迟补偿（`render_latency_control`）→ `flex_1` 弹性空白 → 竖分隔线（1px × 19px，`BORDER`）→ `channels-toggle` 按钮 → 文件图标与当前文件名。
- 延迟补偿从状态栏移到原来「展开通道」按钮所在的位置（目标音域之后），仍使用 108px 宽、默认白底细边框、`.focus_ring(false)`、`.border_color(BORDER_SOFT)` 的 NumberInput 和 11px 半粗体标签，带 `ms` 单位。
- 「展开通道」按钮移到图二圈出的右侧空白（文件名之前），竖分隔线位于其左侧，把控制区与按钮分隔开；按钮仍带 `shadow_xs` 与 Chevron 图标，折叠/展开语义不变。
- 状态栏右侧删除了延迟补偿标签、NumberInput、ms 和旧竖分隔线，只保留 BPM 与管理员/权限入口。
- 文件名容器额外设置 `min_w_0`、`overflow_hidden`、`whitespace_nowrap`、`truncate`，在最小窗口宽度或长文件名时允许收缩而不挤出按钮。
- 调试版真实窗口验证：默认折叠态行内依次可见「倍速 → 目标音域 → 延迟补偿 − 0 + ms → 空白 → 竖分隔线 → 展开通道 → 文件图标与文件名」；状态栏右侧仅 BPM 与标准权限/管理员。点击「展开通道」后通道条显示、按钮文案变为「收起通道」，分隔线与位置保持。
- 39 项单元测试通过。

## 倍速/目标音域/延迟补偿统一浅灰样式并各加分隔符

- `render_latency_control` 的 NumberInput 改为与倍速/目标音域一致：`.appearance(false)`、`.bg(SURFACE_3)`、`.rounded(CONTROL_RADIUS)`、宽 108px；去掉了默认白底外观的 `.focus_ring(false)`/`.border_color(...)`。因为 `appearance(false)` 不绘制外框也不会显示焦点 ring，聚焦时与其它浅灰 NumberInput 一样没有 outline。
- 新增 `render_toolbar_separator() -> Div`，样式为 1px × 19px、`col(BORDER)`、左右 4px 边距。倍速之后替换原来的 4px 空隙为分隔符；目标音域之后、调用延迟补偿之前再插入一个；延迟补偿之后原有的分隔符保留（位于右侧展开通道按钮之前）。
- 行内顺序为：倍速 → 分隔符 → 目标音域 → 分隔符 → 延迟补偿（含 `ms`）→ 弹性空白 → 分隔符 → 展开通道 → 文件图标/文件名。状态栏仍只保留 BPM 与管理员/权限入口。
- 调试版真实窗口验证（1080×660）：倍速、目标音域、延迟补偿三段都为同样浅灰圆角 NumberInput，之间及展开通道前共三条竖分隔线可见；展开通道仍位于文件名前。另用最小宽度 1000×660 + 超长文件名测试：整行不溢出，文件名正确以省略号截断，各控制与分隔符完整显示。
- 39 项单元测试通过。

## 音轨下拉忽略 0 音符空音轨

- 新增 `track_combo_options()`：遍历 `midi.tracks` 时，`track.note_count == 0` 的音轨直接 `continue` 跳过；其余音轨保留 `(真实 MIDI 音轨索引, "{:02} · 名称（N 音符）" 标签)` 的映射。显示的编号仍使用真实 `index + 1`（因此可能从 `02` 开始，不会重新编号）。
- `track_combo_labels()` 返回「全部音轨」+ `track_combo_options()` 的标签；订阅 `ComboboxEvent::Change` 时从选项的 value/label 反查真实音轨索引，而不是用过滤后位置当索引；`sync_track_combos` 也按真实索引查找标签后回显。
- 调试版真实窗口验证：使用含 5 个轨道的 `星河练习曲.mid`（轨道 01 只有 0 音符速度/拍号信息），展开音轨下拉仅显示「全部音轨」+ `02 · 主旋律…(64 音符)`、`03 · 和声…(24 音符)`、`04 · 低音…(32 音符)`、`05 · 节拍…(64 音符)`，0 音符的 01 不再出现；选择 `02` 后 `config.ini` 的 `Track=1`（真实索引 1），Toast 显示「通道 1 已选择音轨 2」，映射正确。
- 39 项单元测试通过。

## 顶部 TabBar 与联网内容搜索/下载

- 新增 `AppTab { Local, Online }` 状态与 `render_tab_bar`：GPUI Kit `TabBar::new("main-tabs").underline().with_size(Size::Medium).selected_index(...)`，两个 `Tab` 分别为「当前内容」与「联网内容」；`on_click` 通过 `Entity::update` 更新 `active_tab`，当前内容分支完整保留原播放列表/播放控制/通道/状态栏。
- 新增 `online` 模块（`reqwest 0.12` 的 blocking + JSON + rustls-tls；`std::thread` + `mpsc` 在后台搜索/下载，33ms `poll_runtime` 中用 `try_recv` 取结果，不阻塞 UI）：
  - `search(query,page)` 调用 `https://midishow.tdgzs.top/api/search?q=...&page=N`，解析 `results` 为 `OnlineMidi`。中转服务的某些结果会给 `rating` 等数字字段返回 `null`，使用 `null_or_default` 反序列化辅助把 `null` 视作缺省值，避免整个结果列表解析失败。
  - `download(item,dir)` 先 `POST /api/fetch` 取带签名的文件地址，再用同一客户端 UA/请求头下载并校验 `MThd` 头；保存到配置目录旁 `midishow/<标题> [<id>].mid`。
- 联网内容 UI：搜索输入框（Enter 或「搜索」按钮触发）、状态行、上一页/下一页、白色结果列表卡片（每行显示序号、标题、作者、时长、下载量、音轨数、大小与「下载」按钮）、页底数据来源说明。搜索中/无结果/错误/搜索失败各有独立状态；下载中按钮禁用并显示「下载中…」。
- 下载成功：通过 `Playlist::add_file` 加入当前播放列表，调用 `load_track` 载入并保存配置，状态栏 Toast「已下载并加入当前播放列表：…」。下载失败/断连通过 Toast 显示服务端错误。
- **数据源说明**：开发实测 `www.midishow.com` 的 `/search/result` 对程序请求返回 HTTP 403 Cloudflare Challenge，且该站没有公开 JSON API（参考公开逆向实现也注明 Cloudflare 限制）。因此实际使用社区公开中转 `midishow.tdgzs.top`（从 midishow.com 抓取并缓存搜索结果/文件），界面底部与 README 已明确标注；未把中转说成官方 API。
- 调试版真实窗口验证：顶栏两个文字标签正确显示与切换；「联网内容」搜索「雪」返回 20 条结果，首项「雪的梦幻 Snow dreams」显示 `咕咚 · 02:44 · 300 次下载 · 2 轨 · 7.51 KB`；点击其下载按钮，下载状态完成并生成 `midishow\雪的梦幻 Snow dreams [15025].mid`（7691 字节）；切回「当前内容」后播放列表从 1 首变 2 首、新曲已载入，配置 `FileCount=2` 且 `LastFile` 指向下载文件，状态栏 Toast 显示下载成功。
- 39 项单元测试通过。

## 联网搜索结果增加「已下载」标记

- 新增 `online::playlist_has_item(files, item)` 纯函数：遍历所有 `config.playlists` 中的曲目路径，先检查文件 stem 是否以 ` [<MidiShow id>]` 结尾（应用下载命名规则，大小写不敏感），否则取去掉扩展名、去掉 ` [数字]` 后缀并仅保留字母数字的归一化标题，与当前结果的归一化标题比较；标题会先去掉 `.mid`/`.midi` 结尾。
- `render_online_result_row` 每行计算 `downloaded`（传入所有播放列表的文件路径）；已存在时把右侧「下载」按钮替换成绿色圆角胶囊：`Mint_Dark` 背景、`Mint` 前景、`IconName::Check` + 「已下载」。下载中仍显示「下载中…」按钮；未下载的结果保持原下载按钮。
- 标记是渲染时根据当前配置计算，下载成功（服务端加入播放列表后）立即变为已下载；在本地或任意播放列表增删文件后也会反映最新状态。
- 调试版真实窗口验证：在配置中放入 `雪城.mid`（同名手动文件）与 `雪的梦幻 Snow dreams [15025].mid`（带 ID 的下载命名），联网搜索「雪」后第 01 行「雪的梦幻 Snow dreams」与第 04 行「雪城」均显示绿色「✓ 已下载」，其余结果仍显示「下载」按钮；同时验证了 ID 优先匹配与标题回退匹配。
- 39 项单元测试通过。

## 「已下载」标记与「下载」按钮统一高度

- 原「已下载」标记是自建的 `div.h(32)` 胶囊，实测视觉上比 GPUI Kit `Button` 的 Medium 按钮更高。改为同一个 GPUI Kit `Button` 组件：`Button::new(("online-downloaded", index)).with_size(Size::Medium).icon(IconName::Check).label("已下载").disabled(true)`，实例样式覆盖为 `#D3F3DF` 背景与边框、`MINT`（#0F766E）文字/图标。
- 通过 `.disabled(true)` 使标记不可点击；禁用态会重放调用者的 `instance_style`，因此保留薄荷绿配色，但高度、字体、左右内边距和圆角均直接来自 Button Medium 本身，与「下载」按钮完全一致。未下载结果的下载按钮保持不变。
- 调试版真实窗口截图验证：搜索「雪」后，第 01 行（ID 匹配）与第 04 行（标题匹配）的「✓ 已下载」与第 02 行「下载」按钮上下边缘对齐，高度一致；其余功能未变化。
- 39 项单元测试通过。

## 试听模式（内置 MIDI 播放器）

- 在播放控制栏「单音模式」右侧新增 `试听模式` 按钮：`Button::new("audition-toggle").with_size(Size::Medium).shadow_xs().icon(IconName::Mic).label("试听模式")`，激活时 `primary()` 黑色高亮；带"通过内置 MIDI 播放器试听所选曲目，不向游戏发送按键" tooltip。按钮只改变 `Engine` 的试听状态，不写配置。
- `core/audition.rs` 使用 Windows 自带的 WinMM MIDI 输出：`midiOutGetNumDevs()`、`midiOutOpen(MIDI_MAPPER)`、`midiOutShortMsg`、`midiOutReset`、`midiOutClose`（`windows-sys` 新增 `Win32_Media` / `Win32_Media_Audio` 特性）。本机枚举到 1 个输出设备：`Microsoft GS Wavetable Synth`。设备打开失败时返回可读错误并在状态栏 Toast「试听模式开启失败：…」，同时关闭试听状态。
- `core/engine.rs` 新增 `audition` 状态、`AuditionEvent` 与后台线程私有的 `AuditionOutput`：从 `MidiFile::notes_sorted()` 生成原始 Note On/Off 事件（含 pitch、velocity、channel、program；跳过 0 时长与 0 力度音符，同时间 Off 排在 On 前，避免同音粘连），按原始 MIDI 的全部音轨播放；**完全绕过** `plan_events` / `KeyEvent` / `KeyboardSimulator` 的按键发送路径，试听播放期间不会向游戏窗口发送模拟按键。
- 发送事件时每个通道仅在 program 变化时发 Program Change，再发 `0x9n note velocity` / `0x8n note 0`；`release_pending`（暂停、停止、seek、AB 回绕、自然结束、配置变更、切歌、切换模式）会调用 `midiOutReset` 并清空每通道 program 缓存，再按当前时间重置 `audition_next_idx`，避免音符卡住。原有 speed、AB loop、暂停/seek/定时与完成序列逻辑继续共用。
- UI：模式开启后状态栏显示「试听模式 · 正在通过内置 MIDI 播放器试听所选 MIDI（不向游戏发送按键）」；暂停/待机显示对应提示。切换模式时先停止当前演奏并 Toast 说明，再调用 `engine.set_audition_mode`；快照新增 `audition`、`audition_error`，`poll_runtime` 捕捉打开设备错误并提示。
- 调试版真实窗口验证：加载 19 秒示例曲目，点击「试听模式」后按钮 Primary 高亮且无错误 Toast；点击「播放」后进度从 00:11 走到 00:13（NTP 时间同步走时），状态栏显示正在通过内置 MIDI 播放器试听；点击「停止」后正常停止，再次点击「试听模式」后按钮恢复默认样式、Toast 显示已恢复正常按键演奏，进程保持运行。
- 39 项单元测试通过。

## 播放列表编号 Tag（歌名后）

- 播放列表曲目行的标题现在先按文件名末尾的 ` [数字]` 拆出 MidiShow 编号：新增 `split_playlist_number` 返回 `(Option<&str>, &str)`，仅末尾空格 + 方括号 + 全 ASCII 数字才识别（如 `植物大战僵尸 之一 [15433].mid` → 编号 `15433`、歌名 `植物大战僵尸 之一`）；无编号文件标题完全不变。
- 编号不再以 `[15433]` 形式留在标题文本末尾，而是用 GPUI Kit 官方 `Tag::custom(col(0xEFF6FF), col(BLUE), col(0xEFF6FF))`、`with_size(Size::Small)`、`rounded(px(6.))`、`font_weight(SEMIBOLD)` 显示在歌名**后面**（纯数字、无方括号），颜色为 `#EFF6FF` 背景/边框与 `#0369A1` 文字。标题与 Tag 位于同一个 `h_flex` 行内，Tag `flex_shrink_0`，长标题用 `min_w_0 + truncate` 收缩，编号仍可见。
- 只改变显示：磁盘文件名保持 `... [id].mid` 不变；播放列表搜索、已下载 ID/标题匹配、在线导入与排序逻辑不变；拖拽浮层标题改用去掉编号后的歌名。无数字后缀的普通 MIDI 保持原布局。
- 调试版真实窗口验证：用 `植物大战僵尸 之一 [15433].mid` 载入后，行内显示 `植物大战僵尸 之一` 后接浅蓝 Tag `15433`；用 15 首下载曲目列表验证多行均按歌名后 Tag 排布；用 `DNF 迷妄之塔 Illusiontower (Full Version) [75166].mid` 验证长标题仍完整显示且 Tag 位于歌名后。像素采样确认 Tag 背景为 `#EFF6FF`。
- 39 项单元测试通过。

## 删除图标统一为垃圾桶（Trash）

- 全局搜索 `IconName::Delete`：仅有两处业务使用——播放列表顶部「删除」按钮（`render_playlist_panel`）与曲目行移除按钮（`render_track_row` 的 `round_button`）。两处均改为 `gpui_kit::assets::IconName::Trash`（Lucide `trash.svg`）。
- 组件默认 `gpui_kit::component::IconName` 的默认图标表只有 `icons/delete.svg`（方框 ✕），完整 `gpui_kit::assets::IconName` 才包含 `Trash`；因此 `main.rs` 的资产源由 `gpui_kit::assets::Assets` 改为 `gpui_kit::assets::AllAssets`（嵌入完整 Lucide 目录），`round_button` 的参数类型改为 `impl Into<Icon>` 以同时接受默认图标与完整目录图标。
- 保留按钮的 `Size::Medium`、`shadow_xs`、颜色/尺寸、点击回调与标签文字（「删除」/移除无障碍标签）；未改对话框关闭 `IconName::Close` 等非删除用途的图标。
- 调试版真实窗口验证：加载 18 首曲目的播放列表，顶部「删除」按钮显示垃圾桶图标，每行曲目末尾的移除按钮也显示垃圾桶图标，行高、按钮尺寸和曲目行文字布局未变；截图见 `docs/preview-trash-icons.png`。39 项单元测试通过。

## 下载目标播放列表 Picker（PopupMenu）

- 「联网内容」结果的 `下载` 按钮由立即调用 `start_online_download` 改为 GPUI Kit `Button::dropdown_menu_with_anchor(Anchor::TopRight, ...)` 触发的 `PopupMenu` Picker：标题「下载到播放列表」和分隔线，之后遍历 `config.playlists` 生成全部条目。条目文案为 `列表名 · N 首`，用 `PopupMenuItem::checked(target == current_playlist)` 标记当前列表（视觉为 ✓）；菜单 `min_w(220px)` / `max_w(360px)`，点击条目后通过 `Entity<AppView>::update` 调用 `start_online_download(&item, target, cx)`。
- `start_online_download` 新增 `playlist_index` 参数并先验证目标列表存在；`DownloadOutcome` 新增 `playlist_index`、`playlist_name`。下载完成后优先按「索引 + 名称」定位目标列表，索引失效时按名称回退；如果目标列表被删除，则 Toast 错误并附下载文件路径。
- 目标等于当前列表时，保留原行为：`add_file` → `load_track` → 保存配置并提示「已下载并加入当前播放列表：…」。目标是其它列表时：只 `add_file` 到该列表并保存配置，Toast 显示「已下载到播放列表「…」：…」；不改变当前播放列表、`loaded_path` 与 `LastFile`，也不自动切歌。下载后全列表的已下载判定会立即把该结果变成「✓ 已下载」。
- 调试版真实窗口验证（复制用户配置到独立测试目录，未改用户配置）：2 个播放列表「洛克王国主题音乐 · 19 首」与「新列表 · 0 首」，搜索「雪」后点击第一行「下载」，菜单正确弹出并显示标题、两项列表与当前列表的 ✓；点击「新列表 · 0 首」后等待下载完成，测试配置的 `[Playlist_1]`（新列表）变为 `FileCount=1` 且文件为 `雪… Snow dreams [15025].mid`，`[Playlist_0]` 仍为 19 首、`CurrentIndex=0`、`LastFile` 未变化；结果行变为「✓ 已下载」。
- 39 项单元测试通过。

## 「已下载」匹配修复：同名但不同 MidiShow ID 的曲目不互相误标

- 复现：用户搜索「我的世界」时，搜索结果 01（id `159745`，标题「我的世界」）与 08（id `131478`，标题「我的世界」）都被标记「已下载」。播放列表中实际只有 `我的世界 [131478].mid`（它在另一播放列表），`159745` 仅在同目录磁盘上存在但不在任何播放列表；旧 `playlist_has_item` 在 ID 不匹配后去掉 ` [131478]` 再按标题回退，错误匹配了 01。
- 修复 `src/app/online.rs`：先按文件名末尾的精确 ` [<MidiShow id>]` 匹配；新增 `numeric_bracket_suffix(stem)`，只要文件带 ` [数字]` 后缀但编号与当前结果不同，就 `continue` 跳过标题回退（视为另一首同名曲目）。只有没有数字编号后缀的手动导入文件才使用归一化标题匹配；`title_key` 与安全文件名生成不变。
- 新增单测 `downloaded_match_never_falls_back_to_title_for_different_ids`：`我的世界 [131478].mid` 对 id `159745` 应未匹配、对 id `131478` 应匹配；无编号手动文件 `我的世界.MID` 对 `159745` 仍按标题匹配。`cargo test` → **39 项全部通过**。
- 调试版真实窗口验证：复制当前配置到独立测试目录（未修改用户配置）后搜索「我的世界」，第 01 行 `我的世界`（Happy_348123，id `159745`）恢复为「↓ 下载」；第 02 行 `Haggstrom——我的世界`（id `157955`）与第 08 行 `我的世界`（系斗，id `131478`）仍正确显示「✓ 已下载」，其余结果显示「下载」。截图见 `docs/preview-online-match-fixed.png`。

## 点击「✓ 已下载」跳转对应播放列表并选中曲目

- 原「✓ 已下载」Button 使用 `.disabled(true)`；现移除禁用态并增加 tooltip「点击跳到所在播放列表并选中这首曲目」和 `on_click`，自定义 `#D3F3DF` 背景/边框、`MINT` 文字仍保留。
- 抽出 `online::playlist_file_matches(stem, item)` 作为唯一匹配函数（精确 MidiShow ID 优先；带 ` [数字]` 且 ID 不同时直接 false，绝不标题回退；只有无编号手动文件允许归一化标题回退）；`playlist_has_item` 与新增 `AppView::find_online_item_location` 共用它。后者返回 `(播放列表索引, 曲目索引)`，可定位已下载曲目的真实位置。
- 新增 `AppView::jump_to_downloaded_track(&OnlineMidi, &mut Window, &mut Context<Self>)`：先查找位置；设置 `active_tab = AppTab::Local`；调用 `switch_playlist(playlist_index, window, cx)`（会重置 `selected_track`、清空本地搜索框、保存配置）；再调用 `click_track_row(track_index, cx)` 选中并载入曲目（不调用 engine.play，因此不自动播放），最后调用 `track_scroll.scroll_to_item(track_index)` 并 notify。
- AppView 新增 `track_scroll: ScrollHandle`，本地曲目列表 `#track-list` 通过 `.track_scroll(&self.track_scroll)` 接入；跳转前 switch_playlist 已清空本地搜索（filtered 列表恢复完整列表），因此滚动索引与真实曲目索引一致。
- 调试版真实窗口验证（临时复制配置，未改用户配置）：将测试配置的 `CurrentIndex` 设为 0（洛克王国主题音乐，18 首），联网搜索「我的世界」，点击第 08 行 `我的世界 [131478]` 的「✓ 已下载」后界面回到「当前内容」，播放列表切换为「我的世界 · 5 首」，最后一行「我的世界 [131478]」高亮并显示「已载入」，配置 `CurrentIndex` 从 0 变为 1、`LastFile` 变为 `...\我的世界 [131478].mid`；播放状态保持 Idle（未自动播放）。截图 `docs/preview-jump-downloaded.png`。
- 39 项单元测试通过（本次仅改 UI 逻辑与匹配函数提取，未增加测试数量）。

## 通道数量动态化（可播放音轨数 + 1）

- 移除 `planner::CHANNEL_COUNT = 8` 固定常量；`ChannelConfig::default_channels()` 改为只返回 1 个启用的全部音轨通道。`AppConfig::sanitize` 不再把通道数组 resize 到 8，只保证非空（为空则补 1 个启用通道）。`parse_config` 扫描任意数量的 `Channel_N` 段并扩展通道数组（索引上限 4096 防护），`serialize_config` 不再 `.take(8)`；新增 `config_roundtrips_more_than_eight_dynamic_channels` 测试验证 14 个通道、窗口与轨道字段可往返（总测试数 39）。
- 新增 `playable_track_indices()`（与音轨下拉一致：过滤 `note_count == 0` 的空轨）、`visible_channel_count()`（有 MIDI 时为可播放音轨数 +1，否则 1）、`active_channels()`（只取当前可见前缀）与 `sync_channels_for_midi()`。每次实际加载另一首 MIDI 后：通道 0 `.track = None`（全部音轨），通道 `1..=N` 按真实（升序）非空 MIDI 轨道索引设置 `.track = Some(index)`；重复载入当前曲目不重置。通道存储数组只增长不截断，隐藏的旧设置保留；新增槽位 `enabled=false`，窗口复制自通道 0，移调/自动移调采用 `ChannelConfig::default()`。
- 所有 `engine.set_channels(...)` 改为 `self.active_channels()`（`load_track`、`apply_channels`、`rescan_windows`），确保隐藏的旧通道永远不会参与当前播放；`unload_current` 与移除已载入曲目导致 `midi=None` 时调用 `sync_channels_for_midi()`。切换曲目时移除了旧的「所有通道音轨重置为全部音轨」循环及 Toast。
- UI：`render_channel_bars` 使用 `visible_channel_count()`（并受配置通道数与各控件数组长度限制），2 列布局、`通道1` 全部音轨 + 后续每轨一通道。通道增长到超过原 8 个时，`ensure_channel_controls(window, cx)` 在 33ms poll 前补齐对应的窗口/音轨 Combobox、移调 NumberInput 并注册原有事件订阅（对应通道索引），然后原有 `sync_track_combos` / `sync_window_combos` 填入选项与选中值。展开区包在 `.max_h(px(168.)).overflow_y_scroll()` 的 `channel-bars-scroll` 中，通道超过 4 行时可滚动。
- 调试版真实窗口验证：`samples/星河练习曲.mid` 显示 5 条 MIDI 音轨，其中实际可播放 4 条（轨道 02–05；01 为空），展开后显示 5 个通道，通道 1 全部音轨，通道 2–5 分别显示 `02 · 主旋… / 03 · 和声… / 04 · 低音… / 05 · 节拍…`；`dist/midishow/DNF 迷妄之塔 Illusiontower (Full Version) [75166].mid` 显示 14 条 MIDI 音轨、可播放 10 条（真实索引 3..10,12,13），展开后配置自动扩展为 `[Channel_0]`…`[Channel_10]`（`Track=-1,3,4,5,6,7,8,9,10,12,13`，通道 0 启用、其余默认停用），窗口最高展示 4 行并在底部截断，区域可滚动。截图 `docs/preview-dynamic-channels.png` 与 `docs/preview-dynamic-channels-long.png`。
- 39 项单元测试通过。

## 音轨下拉保留 0 音符空音轨并置灰（不可选）

- 新增 `app::TrackComboItem`（`SearchableListItem<Value = Option<usize>>`）：`None` = 全部音轨，`Some(index)` = MIDI 真实音轨索引；字段 `empty` 为 `note_count == 0`，`disabled()` 返回该值，`render()` 对空音轨使用 `theme::FAINT` 灰色文字。音轨 Combobox 类型从 `SearchableVec<String>` 改为 `SearchableVec<TrackComboItem>`，初始项用 `TrackComboItem::all_tracks()`，动态补齐控件时同样使用新类型。
- `track_combo_items()` 按 `midi.tracks.iter().enumerate()` 全量生成选项（第 0 项全部音轨 + 01.. 每条真实音轨，包含 0 音符轨道），标题仍为 `NN · 名称（X 音符）`；`track_combo_labels()` 作为变更签名。Change 订阅现在直接读取 `Option<usize>`（不再用标签反查）；`sync_track_combos` 只对仍存在的轨道设置选中值，空轨道 item 仍可被程序性地显示为当前 track（若已绑定），但用户点击时由 `disabled()` 阻止改变。再次确认空音轨不占动态通道：通道数量与映射仍由 `playable_track_indices()`（仅非空）驱动。
- 调试版真实窗口验证：载入 `DNF 迷妄之塔 Illusiontower (Full Version) [75166].mid` 后打开音轨下拉，显示灰色 `01 · 音轨 1（0 音符）`、`02 · 音轨 2（0 音符）`、`03 · Hypersonic 2（0 音符）`，其后 `04 · This Midi By Silgm（516 音符）` 等深色可选；点击灰色 `01` 后下拉保持打开、`Channel_0` 的 `Track=-1` 未变。截图 `docs/preview-empty-tracks-gray.png`。39 项单元测试通过。

## 曲目行播放/暂停图标与最后一个播放列表重置

- 曲目行末尾 `round_button(("track-play", index), ...)` 的图标由固定 `IconName::Play` 改为按 `is_playing` 选择 `IconName::Pause` / `IconName::Play`，并添加 tooltip「暂停 / 播放」。`play_track_row` 在当前 `loaded_path == path && snapshot.status == Playing` 时调用 `engine.pause()` 并刷新快照后返回；否则维持原逻辑载入并播放（若当前曲目暂停中则继续）。点击其它行仍切换曲目；主播放按钮、F12 热键、自动切歌均未改变。
- 最后一个播放列表：`open_confirm_dialog` 的 `DialogKind::DeletePlaylist` 分支在 `config.playlists.len() <= 1` 时显示专用提示（最后一个列表将被清空并重置为「默认列表」，磁盘文件不删）和确认按钮「删除并重置」。`confirm_dialog` 中该分支不再提示「至少需要保留一个播放列表」后返回：清空该列表 `files`、`name = "默认列表"`、`current_playlist = index`，清空 `search_query`/搜索框，调用 `unload_current`（清空 `midi`、`loaded_path`、`selected_track`、`last_file`，停止引擎并重同步动态通道），保存配置并 Toast「播放列表已重置为『默认列表』」。有多个列表时仍走原来的移除并调整当前索引逻辑。
- 调试版真实窗口验证 1：载入 `samples/星河练习曲.mid` 点击主播放按钮后，曲目行右上圆形按钮图标变为两条竖线（暂停），tooltip 也变为暂停；截图 `docs/preview-row-pause-icon.png`。
- 调试版真实窗口验证 2（独立单列表测试配置）：只有「默认列表 · 1 首」时点击顶部垃圾桶「删除」，确认框显示最终提示与「删除并重置」；确认后窗口显示「默认列表 · 0 首」与空列表状态，配置 `Count=1`、`[Playlist_0] Name=默认列表`、`FileCount=0`、`CurrentIndex=0`、`LastFile` 不再存在；截图 `docs/preview-last-playlist-reset.png`。39 项单元测试通过。

## 底部工具栏与速度行上下位置对调

- `render_root` 中将 `.child(self.render_bottom_row(window, cx))` 移到 `.child(self.render_speed_pitch_row(cx))` 前，并把 `render_channels_collapsible(cx)` 保留在速度行之后。新顺序为：播放列表 → 播放控制 → 进度条 → 底部工具栏 → 倍速/目标音域/延迟补偿行 → 可折叠通道区 → 状态栏。
- 只调整布局子元素顺序，未改变 `render_bottom_row` / `render_speed_pitch_row` / `render_channels_collapsible` 的内部实现、按钮行为或尺寸。调试版真实窗口验证：NTP/定时/键位行现在显示在速度行上方；展开通道按钮及文件名仍在下一行右端，通道区展开后紧贴速度行。截图 `docs/preview-tool-row-order.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 倍速改为按钮 + Picker 菜单（2.0×–0.5×）

- `render_speed_pitch_row` 中旧倍速组与第一个竖分隔线已在上一阶段移除；倍速交互入口原为播放控制行 `试听模式` 右侧的宽 `NumberInput`。现改为 `Button::new("speed-menu")`：`with_size(Size::Medium).shadow_xs().icon(gpui_kit::assets::IconName::Gauge).label(format!("倍速 {:.1}×", self.config.speed))`，白底默认按钮样式与「随机播放」按钮一致但图标使用共享图标目录中的速度表 `Gauge`（替换先前的 `ChevronsUpDown`）。
- 按钮 `dropdown_menu_with_anchor(Anchor::TopLeft, ...)` 菜单使用 `min_w(px(160.))`、`label("播放倍速")`、`separator()`；四个 `PopupMenuItem` 依次为 `2.0×`、`1.5×`、`1.0×`、`0.5×`，当前速度匹配时 `.checked(true)`。点击选项通过 AppView 实体调用新增 `set_speed_preset(speed, cx)`：更新 `config.speed`、`engine.set_speed(speed)`、`save_config_quiet(cx)`，Toast「播放倍速 · {speed:.1}×」。下方目标音域、延迟补偿、展开通道、文件名保持原位置。
- 调试版真实窗口验证：按钮左侧显示 `Gauge` 速度表图标，后接「倍速 当前值×」；点击后菜单显示「播放倍速」标题及 2.0×、1.5×、1.0×、0.5×，当前档带 ✓（截图记录为 2.0× 选中态）。选择档位后按钮文字、Toast、`engine.set_speed` 与 `Speed` 配置同步更新。截图 `docs/preview-speed-in-toolbar.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 倍速按钮前移并添加「下一曲」后的竖分隔线

- `render_transport_row`：删除「下一曲」后的 `div().w(px(2.))`，改为 `.child(Self::render_toolbar_separator())`（复用 1px × 19px、`mx_1`、`bg(BORDER)` 的竖线）；将完整的 `Button::new("speed-menu")` 子树从「试听模式」之后移到该分隔线后、`Button::new("mode-cycle")` 之前。
- 新顺序为：上一曲 → 播放/暂停 → 停止 → 下一曲 → 竖分隔线 → 倍速（Gauge 图标 + Picker）→ 播放模式 → 单音模式/和弦分解 → 试听模式 → 弹性留白 → F12 状态。倍速按钮和菜单状态逻辑未改；分隔线间距与下方行使用的 tool bar separator 一致。
- 调试版真实窗口验证：竖分隔线显示在「下一曲」与「倍速 1.0×」之间，倍速按钮在「单曲循环」（播放模式）按钮之前；Picker 菜单的按钮交互仍可用。截图 `docs/preview-speed-position.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 目标音域/延迟补偿移到底部工具栏，NTP 与定时下移

- `render_speed_pitch_row` 的「目标音域」组（标签 + 最小/最大 `NumberInput` 100px + `↔`）、`render_toolbar_separator()`、`render_latency_control()` 三个连续子元素原样剪切到 `render_bottom_row`，插入在 `.child(truncate(&self.config.keymap_name, 22))` 之后、原 `.child(div().flex_1())` 之前。底部工具栏第一行因此为：加载键位 → 保存键位 → 重置键位 → 当前键位名 → 目标音域 → 分隔线 → 延迟补偿。
- 初次直接插入后，1080×660 下右侧 NTP/定时输入框被窗口边缘裁切（宽度不足）。于是把 NTP 状态计算（`now_ms`/`ntp_text`/`toggle_schedule`）与 NTP 胶囊、分隔线、`定时` 标签、定时输入框及 `定时/取消定时` 按钮整组移到 `render_speed_pitch_row` 左侧，放在其 `.flex_1()` 之前；`render_speed_pitch_row` 余下的竖分隔线、`channels-toggle` 与文件图标/文件名仍在弹性留白右侧。删除 `render_bottom_row` 末尾的 `.child(div().flex_1())` 并把未再使用的 window 参数标记为 `_window`。
- 调试版真实窗口（1080×660 与最小 1000×600）验证：第一行「…FF14 默认键位 → 目标音域 48 ↔ 83 → 延迟补偿 0 ms」全部显示；第二行「NTP → 定时 → 定时」位于左侧，右侧「展开通道 / 星河练习曲」完整显示；无裁切。截图 `docs/preview-pitch-latency-moved.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 目标音域改用 GPUI Kit Slider 的 Range 模式

- 删除 `AppView` 的 `pitch_min_input` / `pitch_max_input` 字段、两个 `InputState` 创建代码与对应的 `InputEvent::Change` 订阅；新增 `pitch_range_slider: Entity<SliderState>`，初始化 `min(0.0).max(127.0).step(1.0).default_value((config.pitch_min as f32, config.pitch_max as f32))`。
- `pitch_range_slider` 的 `SliderEvent::Change | Release` 处理器解构 `SliderValue::Range(start, end)`，分别 `round().clamp(0.0, 127.0) as u8` 并做 min≤max 防护；有变化时写入 `config.pitch_min/max`，调用 `engine.set_options(this.config.options())`、`save_config_quiet(cx)`、`cx.notify()`。键位预设切换改用 `sync_pitch_slider(window, cx)` 将新音域写回 `state.set_value((min,max), window, cx)`。
- 渲染：将底部工具栏 `目标音域` 组内两个 100px NumberInput 与 `↔` 替换为 168px 宽的 `Slider::new(&self.pitch_range_slider).w_full()`，右侧以 56px 宽、右对齐、Consolas 11.5px 显示 `format!("{} ↔ {}", self.config.pitch_min, self.config.pitch_max)`。组宽由原约 281px 变为约 282px，工具栏在最小 1000×600 窗口下仍完整显示。
- 调试版真实窗口验证：初始 `48 ↔ 84`（FF14 默认）；点击轨道靠右位置后读数变为 `48 ↔ 110`，测试配置 `PitchMin=48`、`PitchMax=110`；截图 `docs/preview-pitch-range-slider.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 底部功能区用 GroupBox 分为左中右三块

- 新增 `use gpui_kit::component::group_box::GroupBox`。把原 `render_bottom_row` / `render_speed_pitch_row` 替换为一个 `render_control_groups(&self, cx)`：根节点 `h_flex().items_stretch().gap_2().w_full().flex_shrink_0()`，内有三栏容器：左 `w(px(292.))` 固定、中 `flex_1().min_w(px(0.))`、右 `w(px(200.))` 固定；`render_root` 原先两行两次调用改为 `.child(self.render_control_groups(cx))`，通道折叠区仍在其后。
- 三个 GroupBox 均为 `GroupBox::new().id(...).title(...).border_1().border_color(BORDER_SOFT).rounded(CONTROL_RADIUS).bg(SURFACE).shadow_xs().pt_1().px_2().pb_2().gap_1()`；标题是 10.5px SEMIBOLD `MUTED` 文本。左「键位」：键位三个按钮（间距 `gap_1`）+ 当前键位名；中「音域 · 延迟 · 定时」：第一行目标音域 Range Slider（宽度由 168 调为 150px 以容纳三栏）与读数、`render_toolbar_separator`、`render_latency_control()`，第二行 NTP 胶囊、分隔线、定时标签、108px 日程输入、定时按钮；右「通道与信息」：第一行展开通道按钮，第二行文件图标与文件名（min_w_0/truncate）。
- 初始实现后检查 1080×660 截图，三栏完整；把测试配置改到最小 1000×600 后再次启动，三栏及所有控件也完整显示、无重叠截断。截图 `docs/preview-control-groups.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 通道按钮移至播放控制行，文件信息移至状态栏

- `render_transport_row` 在 `试听模式` 按钮之后、`div().flex_1()` 前插入原 `channels-toggle` Button 子树（ChevronUp/Down 图标、展开/收起文案、tooltip、`channels_expanded` 切换回调原样保留）。点击后展开通道条位于 GroupBox 下方。
- `render_status_bar` 计算 `current_file`，在右侧 `flex_shrink_0` 区域中 BPM 文本前插入文件信息：`h_flex().items_center().gap_2().min_w_0().w(px(170.)).justify_end()`，内含 `IconName::FileText` 图标与由 `truncate(&current_file, 42)` 生成的可截断文件名；`justify_end()` 使信息靠近 BPM（绿圈位置），`min_w_0/overflow_hidden/whitespace_nowrap/truncate` 保证长文件名以省略号显示。
- 因为右侧 GroupBox 的按钮和文件信息均已移出，删除 `render_control_groups` 的 `info_group` 构建与右栏容器，底部剩左「键位」（292px 固定）和右侧自适应宽度的「音域 · 延迟 · 定时」GroupBox；`render_channels_collapsible` 仍在底部。
- 调试版真实窗口验证：折叠态「展开通道」位于 `试听模式` 右侧；点击后按钮变为「收起通道」并正常展开 5 个通道；状态栏显示 `FileText 星河练习曲 BPM: 96 | 4/4`，文件信息紧邻 BPM 左侧。截图 `docs/preview-toggle-status.png`、`docs/preview-toggle-status-expanded.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 底部改为参考图的单行圆角工具栏

- `render_control_groups(&self, cx) -> impl IntoElement` 改为返回一个无标题的 `GroupBox::new().id("bottom-dock")`：`border_1/border_color(BORDER_SOFT)/rounded(CONTROL_RADIUS)/bg(SURFACE)/shadow_xs().p_2()`；内部一条 `h_flex().items_center().gap_2().w_full()`，顺序为：`加载键位`/`保存键位`/`重置键位` → `render_toolbar_separator()` → `音域` 标签 + 50px 读数 + 120px `Slider` → 分隔线 → `render_latency_control()` → 分隔线 → NTP 胶囊 + `定时` 标签 + 100px `schedule_input` + `toggle_schedule`。GroupBox 标题、两栏与两行布局均已移除；当前键位名移入 `加载键位` button tooltip。
- 调试版真实窗口验证：1000×740 与 1080×660 下该单行工具栏所有控件完整显示、无重叠溢出；1000px 时右端 `定时` 按钮仍完整，1080px 时条内有多余留白。下方原有状态栏（提示、文件信息、BPM、权限入口）未改。截图 `docs/preview-bottom-dock.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 音域区改为只读显示（移除 Range Slider）

- 删除 `src/app/mod.rs` 中 `pitch_range_slider: Entity<SliderState>` 字段、`let pitch_range_slider = ...` 初始化代码、对应 `SliderEvent` 订阅、`sync_pitch_slider` 方法以及 `select_keymap` 里的调用；`src/app/render.rs` 的底部工具栏删除 `.w(px(120.)).child(Slider::new(...))` 子元素，读数容器不再设为 50px 右对齐，而是按内容自然宽度显示在「音域」标签后。
- `config.pitch_min/max`、`select_keymap` 中按 FF14 / 燕云十六声设置 48–84 / 48–83 的逻辑、`engine.set_options(config.options())` 及配置字段不变；音域只作为当前范围的只读展示，不再有任何滑块/输入框设置入口。
- 调试版真实窗口截图确认工具栏显示「音域 48 ↔ 84」后直接接竖分隔线与延迟补偿，原 120px 滑块消失；截图 `docs/preview-pitch-display-only.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 单音模式 / 和弦分解按钮加上图标

- `render_transport_row` 的 `decompose_button` 在 `.label(...)` 前新增 `.icon(...)`：`self.config.decompose` 为 true 时用 `gpui_kit::assets::IconName::Music`（双音符），否则用 `gpui_kit::assets::IconName::Music2`（单带符尾音符）；按钮原有默认/Primary 样式、点击把 `config.decompose` 取反并调用 `toggle_decompose` 的逻辑未改。
- 调试版真实窗口验证：默认 `Decompose=0` 截图显示单音符 +「单音模式」；把测试配置设为 `Decompose=1` 重启后显示双音符 +「和弦分解」且按钮为 Primary 黑色。截图 `docs/preview-mode-single.png`、`docs/preview-mode-chord.png`（同时更新 `docs/preview.png`）。39 项单元测试通过。

## 定时/NTP 互换与底部最右的状态文字 Toggle

- 将底栏的 NTP 胶囊与定时组互换：延迟补偿后依次为 `定时` 标签、100px 的 `schedule_input`、`toggle_schedule` 按钮、NTP 胶囊；`render_control_groups` 中重排了这两个子块，未改任何按钮/输入处理。
- 底部最右端的 `Toggle` 仍有 `div().flex_1()` 弹性留白在前，保证 1080×660 与 1000×740 下贴最右；新增 `.label(if self.channels_expanded { "收起通道" } else { "打开通道" })`，图标随后为 `ChevronUp` / `ChevronDown`，按钮为浅灰底圆角。`checked`、`on_click` 及 `Collapsible` 逻辑不变。
- 加入状态文字后 1000px 下定时输入框曾被压缩，故将底栏 `h_flex` 的 gap 从 `gap_2` 降到 `gap_1`；重测 1000×740 与 1080×660，定时输入时间、NTP、最右 Toggle 均完整显示。截图 `docs/preview-channel-toggle.png`（显示打开通道）、`docs/preview-channel-toggle-on.png`（显示收起通道并展开），并更新 `docs/preview.png`。39 项单元测试通过。

- Toggle 文字前增加 `gpui_kit::assets::IconName::SlidersHorizontal`（`.icon(...)` 在 `.label(...)` 之前），并在标签字符串前加空格留出图标间距；按钮顺序为滑块图标 → 「打开通道 / 收起通道」→ 上/下箭头，仍由 `div().flex_1()` 推到最右。1000×740 真实窗口下点击验证：关闭态显示滑块图标 +「打开通道」，打开后显示滑块图标 +「收起通道」+ `ChevronUp` 并展开通道条。截图同 `docs/preview-channel-toggle.png` / `docs/preview-channel-toggle-on.png`。39 项单元测试通过。

## 未进行的验证

- 未实际启动《燕云十六声》或其它游戏验证真实按键注入；原因：当前环境没有运行中的游戏，且注入验证会实际操控游戏。
- 未在自动化中触发 UAC 确认框；发布版自动提权路径通过代码审查，冒烟测试使用 `GO_MIDI_NO_ELEVATE=1` 跳过。
- 未对所有游戏客户端测试 `PostMessage` 兼容性；部分使用 Raw Input / DirectInput 的游戏可能需要在界面把窗口设为「未选择」改用前台的 SendInput，或使用管理员权限。
- 未通过人耳/录音对试听模式的实际音量与音色做听感验证；已验证 Windows MIDI 输出设备打开成功、播放线程无错误、进度与试听状态正常推进。

- 最终补丁验证（2027-01-03，试听开启后 AI 调整无声）：Windows MIDI 单句柄竞态用临时 Rust 探针复现并确认 wait 方法后两种状态均通过；移除探针后全量 `cargo test --release --lib` 为 **44 passed; 0 failed**。

- 联网搜索结果精确 ID 匹配（2027-01-03）：用户反映 AI 生成的 `海阔天空.mid` 导致其它同名在线版本全部显示已下载。检查 `online::playlist_file_matches` 发现无编号文件名回退到 `title_key` 标题比较，导致 AI/手动无 ID 同名文件匹配所有同名结果。移除 `title_key` / `numeric_bracket_suffix` 和标题回退，只保留文件名末尾 ` [id]` 后缀（忽略大小写）匹配；无 ID、空 ID、不同 ID 均返回 false。更新 `downloaded_match_requires_exact_midishow_id` 覆盖这些情况。`cargo test --release --lib` **44 passed; 0 failed**。未构建 Web 端。

- 曲目列表绿色「AI转换」标签（2027-01-03）：`AppConfig` 增 `ai_generated_files`，`[AIGenerated] Count/File_i` 序列化/解析在配置往返测试中验证。`finish_ai_transcription` 成功后记录绝对路径并保存；`rename_midi_file_by_path` 同步重命名 marker。`render_track_row` 在曲名与数字 Tag 后渲染绿色 `Tag::custom(GREEN_DARK, GREEN, GREEN_DARK)` 文案「AI转换」。`backfill_ai_generated_files` 启动时补录旧曲目：`looks_like_legacy_ai_path` 用 `(AI)` 文件名或 `looks_like_ai_export` 的规范重编码逐字节比对。临时 Rust 探针扫描现有 `dist/midishow` 识别出 `花海.mid`、`海阔天空.mid`、`慌啥子嘛.mid` 及多个带 `(AI)` 的旧导出；未标记 `海阔天空-钢琴版 [77837].mid` 等下载曲目。新增 `canonical_ai_export_is_recognized_for_legacy_backfill`；全量 `cargo test --release --lib` **45 passed; 0 failed**。未做界面截图实测，未构建 Web 端。

- 顶部新增「设置」Tab（2027-01-03）：`AppTab::Settings`，TabBar 第四项，`render_root` 接入 `render_settings_tab`（最大宽 1000，内部 `settings-scroll` 可纵向滚动）。三张卡片：播放与演奏（PlayMode 5 项、倍速 0.5/1.0/1.5/2.0×、和弦分解、延迟补偿 −10/+10/清零、目标音域 min/max −/+）、AI 默认（CPU/GPU、small/medium/large，与第二步共用状态）、配置（显示 config.ini 路径、打开配置文件夹、恢复默认设置）。新增 `set_play_mode`、`reset_settings_to_defaults`（重置播放/AI 默认字段并同步 speed_slider/speed_input/latency_input 与 engine，保留播放列表/键位/窗口/MIDI/AI 来源标记）。`cargo check --release --lib` 通过；`cargo test --release --lib` **45 passed; 0 failed**。未做界面截图实测，未构建 Web 端。

- 联网下载失败 AlertDialog（2027-01-03，替代右上角 Alert）：用户要求取消右上角红色 Alert 改用截图的 GPUI Kit AlertDialog。已删除 `download_alert` 状态、`render_download_alert` 与 Alert 覆盖层；native `show_download_error(window, cx, detail)` 调 `window.open_alert_dialog(cx, ...)`，builder 返回 `alert.title("下载错误").description(detail.clone()).ok_text("知道了").on_ok(|_,_,_| true)`。`poll_runtime` 将 window 传入 `poll_online(window,cx)`，native Err / channel disconnected 均走 modal helper；Toast 仍保留。Wasm async 分支保留两参数 fallback Toast（未构建 Web）。`cargo check --release --lib` 通过；`cargo test --release --lib` **45 passed; 0 failed**。未做界面截图实测。

- 下载错误对话框居中与和弦分解按钮（2027-01-03）：`show_download_error` builder 增加 `.centered()`；设置页 `settings-decompose` 从 `ai_option_toggle`/`Toggle` 换成默认 `Button` + `with_size(Medium).shadow_xs()`，label 按状态切换「开启和弦分解」/「关闭和弦分解」，点击 `toggle_decompose(!config.decompose)`，说明增加当前状态文字。`cargo test --release --lib` **45 passed; 0 failed**。未做截图实测，未构建 Web 端。

- Tab 更名（2027-01-03）：`render_tab_bar` 可见标签从「AI音乐转MIDI」「设置」改为「音频转MIDI」「全局设置」，`render_settings_tab` 页内标题改为「全局设置」，TabBar 索引与 AppTab::Settings 等逻辑保持不变；当前 README/reference 标签已同步。`cargo test --release --lib` **45 passed; 0 failed**。

- 「转换完成后保留 MuScriptor 后台内存」Checkbox（2027-01-03）：config 新增 `ai_keep_backend_in_memory` 并读写 `[General] AIKeepBackend`，roundtrip/default 测试扩展。`render_settings_tab` AI 卡片新增 `gpui_kit::component::checkbox::Checkbox`（id `settings-ai-keep-backend`，`.with_size(Size::Medium)`、`.label(...)`、`.checked(...)`），on_click 调 `set_ai_keep_backend_in_memory` 保存与 Toast。ai_native 增 `KEEP_BACKEND_RESIDENT: AtomicBool`，`set_keep_backend_resident`/`release_idle_backend`；`release_backend_generation` 在最后一个请求结束且 keep=false 时杀树，keep=true 时保留 `active_requests=0` 的常驻 backend 供下次复用；取消勾选或 reset 会清理空闲后台。`AppView::new` 按配置初始化原子开关。`cargo test --release --lib` **45 passed; 0 failed**。未做界面/完整内存复用实测，未构建 Web 端。
