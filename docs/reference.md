# GO_MIDI! 使用与开发参考

> 本文件是从 README 拆出的完整使用与开发说明。快速入口见 [README](../README.md)，完整迭代记录见 [更新记录](changelog.md)。

## 快速开始（以《燕云十六声》为例）

1. 运行 `GO_MIDI-Rust.exe`。发布版启动时会请求管理员权限（UAC），用于向游戏窗口发送按键。
2. 点击顶部 **导入文件**，选择 `.mid` / `.midi` 文件。导入后曲目会出现在播放列表，单击可载入。
3. 左下角点击 **加载键位** → 选择 **燕云十六声**。目标音域会自动设为 `48–83`，使用内置的 Shift / Ctrl 修饰键位。
4. 在 **通道 1** 点击窗口下拉框，选择《燕云十六声》的窗口。
   - 选中具体窗口后，程序用 `PostMessage` 发送键盘消息，不会抢走游戏焦点。
   - 如果保持 **未选择**，则使用 `SendInput` 发送到当前前台窗口（也可以正常使用，但要保持游戏在前台）。
   - 如果游戏以管理员身份运行，本程序也需要管理员权限。
5. 点击 **播放**，或在任意窗口按 **F12**。再次按 F12 暂停/继续。

只想先听听 MIDI 的效果时，不需要设置游戏窗口和键位：选中曲目 → 点击 **试听模式** → 点击 **播放**，即可用软件内置 MIDI 播放器试听（不会向游戏发送按键）。想从 MidiShow 找歌时，切换到顶部的 **联网内容** 标签，搜索并下载即可。

没有专门的「键位设置」页面：常用操作都在这一个页面里，不需要切页。

界面控件主要使用 GPUI Kit 组件库：按钮使用 `Button`、输入使用 `Input` / `NumberInput`、音轨使用 `Combobox`、播放进度使用 `Slider`；没有使用 `canvas`、`paint_quad` 或自绘像素控件。AB 循环点使用进度条上方的箭头标记与右键交互。

所有按钮统一使用 GPUI Kit 的 **`Size::Medium`**（32px 高）；顶部操作、通道卡片、选择器、对话框与状态栏按钮的尺寸保持一致，紧凑布局的行高也据此适配。

按钮统一带有 GPUI Kit 的 `shadow_xs` 轻阴影，使浅色中性界面里的可点击控件层次更清楚。

普通按钮使用 GPUI Kit 的 **Default 样式**：白底、浅灰细边框、深灰文字与轻阴影；播放、选中的通道及定时确认等主操作保留 GPUI Kit 的 **Primary** 黑底白字样式，危险操作使用浅红底 Danger 样式。

默认窗口为 **1080×660**（最小 1000×600），采用紧凑单页布局。播放控制行在「下一曲」后有竖分隔线，随后是带 Gauge 速度表图标、显示当前倍速的「倍速 1.0×」按钮（与播放模式按钮同款，点击弹出档位 Picker 菜单），再依次是播放模式按钮、单音模式、试听模式；当前文件名显示在底部状态栏右侧、BPM 之前。下方是一条 GPUI Kit **GroupBox** 横向圆角工具栏（无标题，白底浅灰描边），从左到右依次是加载/保存/重置键位 → 音域只读数值（如 `48 ↔ 84`） → 延迟补偿 → 定时控件（`定时` 标签、时间输入框、定时按钮）→ NTP 时钟；最右端由弹性留白推到边缘的是浅灰圆角按钮式 **通道 Toggle**：关闭显示带滑块图标的「打开通道」+向下箭头，打开显示带滑块图标的「收起通道」+向上箭头。当前键位名放在「加载键位」按钮的悬停提示中。打开 Toggle 可展开当前曲目的 **动态数量通道条**，关闭则折叠。通道数量 = **可播放（非空）音轨数 + 1**：通道 1 是全部音轨通道，其后每个可播放音轨各占一个通道；空音轨仍会保留在音轨下拉中，以灰色显示且不可选，但不占用通道。通道区域使用 GPUI Kit **`Collapsible`**，默认折叠；展开后以 **2 列**排列（每条约 36px 高），最高 168px（约 4 行），超过时在通道区域内部纵向滚动，不会挤掉播放控制。没有二级通道配置菜单。

## 联网内容（MidiShow 在线搜索）

顶部使用 GPUI Kit `TabBar` 提供标签页：

- **本地内容**：原来的本地播放列表与演奏控制界面，保持原有全部功能。
- **全局设置**：顶部第四个标签，纵向滚动页面包含三张卡片。**播放与演奏**：默认播放模式（单曲播放 / 单曲循环 / 列表播放 / 列表循环 / 随机播放）、默认播放倍速（0.5× / 1.0× / 1.5× / 2.0×）、开启/关闭和弦分解、延迟补偿（−10 / +10 / 清零，单位 ms）、目标音域上下限（最低 / 最高各 − / +，限制 0–127 且最低不高于最高）。**AI 音乐转 MIDI 默认值**：运行设备 CPU/GPU 与模型大小 small/medium/large，与第二步 ToggleGroup 共用 `config.ai_device` / `config.ai_model`；新增 GPUI Kit `Checkbox`「转换完成后保留 MuScriptor 后台内存」（`settings-ai-keep-backend`，绑定 `config.ai_keep_backend_in_memory` / 配置键 `AIKeepBackend`，默认关闭）。勾选后转换结束保留常驻 Python 进程并复用已加载模型；取消勾选立即终止空闲后台，若仍在转换则本次完成后释放；重置默认设置也会关闭并释放空闲后台。**配置文件与默认值**：显示 `config.ini` 路径，可打开配置文件夹或「恢复默认设置」（仅重置上述播放与 AI 默认值，保留播放列表、键位映射、窗口尺寸、MIDI 文件与 AI 来源标签）。所有修改即时应用并调用 `save_config_quiet` 写入配置，无需保存按钮；页面内容超过窗口高度时可滚动，底部状态栏提示「全局设置 · 修改会立即保存到 config.ini…」。
- **联网内容**：搜索并下载 MidiShow 在线曲库的 MIDI。输入曲名、作者或关键词后按 Enter 或点「搜索」；结果列表显示曲名、作者、时长、下载量、音轨数与文件大小，每页 20 条并支持上一页/下一页。点击某行的「下载」会弹出一个 GPUI Kit **播放列表 Picker**（`DropdownMenu` / `PopupMenu`）：菜单列出当前软件的所有播放列表与曲目数，并用 ✓ 标记当前播放列表；点击目标列表后开始下载，MIDI 保存到配置目录的 `midishow/<曲名> [<id>].mid` 并加入所选的播放列表。选择当前播放列表时仍会自动载入（之后切回「本地内容」即可播放）；选择其它列表时只加入目标列表并 Toast 提示，当前列表和已载入曲目不改变。**若搜索结果对应的 MIDI 已存在于任意播放列表中，该行右侧不再显示「下载」，而是显示绿色「✓ 已下载」标记**（只认本应用下载时附加的文件名末尾精确 ` [MidiShow ID]` 后缀；标题相同但 ID 不同的结果不会互相标记，AI 转录 / 手动导入 / 其它来源的无 ID 同名文件也不再被当作已下载）。点击「✓ 已下载」会切回「本地内容」、跳到对应播放列表，并选中/载入该曲目（不自动播放）。

> **接口说明**：`www.midishow.com` 当前不提供公开 JSON API，并会对程序 HTTP 请求返回 Cloudflare 403。因此联网内容通过社区公开中转服务 `https://midishow.tdgzs.top` 的 `/api/search`、`/api/fetch` 获取 **midishow.com 曲库**的搜索结果与文件；界面底部也标注了数据来源。中转服务有每日下载额度限制，额度用尽时会显示服务端返回的错误。下载失败时（站点积分/额度不足、网络错误、服务返回失败、下载到的 MIDI 无法解析或下载请求异常中断等）会弹出通过 `.centered()` 水平垂直居中的 GPUI Kit **AlertDialog** 模态对话框：主标题「下载错误」，副标题直接显示服务端/网络错误原因，只有一个 Primary 主操作按钮「知道了」（Enter 也可确认）；不显示右上角 Alert。对话框是模态的，关闭前会拦截背景操作；底部状态栏同时保留「下载失败：原因」Toast。

![联网内容：MidiShow 搜索结果与已下载标记](preview-online-search.png)

![点击下载后选择目标播放列表](preview-download-playlist-picker.png)

## AI 音乐转 MIDI（Windows / Web）

顶部「音频转MIDI」使用 GPUI Kit **Stepper** 展示四步，Windows 版与 Web 版共用同一套流程与界面：

1. **上传文件**：点击「上传文件」选择音频。上传完成后只记录所选文件，不自动开始转换。
2. **开始转换**：选中文件后进入第二步，显示文件名、运行设备/模型大小 Toggle 以及「开始转换」按钮（不再有「重新上传」，返回上一步即可重选）。点击后显示进度条与进度文字，不再显示圆形加载图标；模型识别音符并实时显示进度。失败时保留文件，可「重新开始转换」或「重新选择文件」。
3. **修改与调整**：生成 MIDI 后进入第三步的类似 DAW 的修改界面：左侧是按音轨着色的钢琴卷帘（动态音高行、小节线、播放头），顶部有「播放 / 暂停」「跟随播放头」和时间读数；右侧「乐器」列出 MuScriptor 返回的每条乐器音轨及其音符数，以及行尾的 **S**（独奏：只播放该乐器）与静音按钮（取消/静音当前乐器），鼠标悬停在某个乐器行时其它音轨的音符会淡化。点击播放使用独立的试听 `Engine` 发声：Windows 通过内置 GS Wavetable Synth，Web 通过 WebAudio；播放中切换 S / 静音会在当前播放头位置重新加载过滤后的音轨，计时继续。`Engine` 的试听路径与主演奏引擎分开，不会向游戏窗口发送按键。
    「速度与小节」可在跟随演奏 / 固定速度间切换，并以 −2 / +2 / ×2 调整 BPM，拍号下拉提供 4/4、3/4、2/4、6/8，另有回到开头和恢复默认；「跟随演奏」和「固定速度」两个按钮等宽铺满整行。右侧的「乐器」和「速度与小节」侧栏在窗口高度不足时可纵向滚动。钢琴卷帘支持滚轮缩放（以鼠标位置为锚点）与 `Shift+滚轮` / 按住左键拖动平移，缩放后自动关闭「跟随播放头」，重新开启后会在当前缩放级别下重新居中；「下一步：选择保存到的列表」按钮位于顶部「上一步」右侧，不再放在底部。确认时以调整后的 BPM 与拍号重新编码草稿；Web 更新内存草稿，Windows 直接重写该 midishow 文件。
4. **选择保存到的列表**：点击「选择播放列表」弹出与下载相同的列表菜单：当前列表会立即载入，其它列表只加入。此界面还提供「重命名 MIDI 文件」按钮：输入不含扩展名的新名称，确认后会重命名 `midishow` 中的文件并同步更新播放列表、已载入路径、内存缓存和后续返回编辑时的草稿路径；重名或非法字符会被拒绝，空名/仅扩展名不合法。

第 2–4 步的标题右侧均有带左箭头的「上一步」按钮：第 2 步返回第 1 步（选择音频后则回到未选文件；转换中返回会中止当前 HTTP 请求并清空待处理事件，Web 还会 abort fetch；Windows 丢弃该任务结果）；第 3 步返回第 2 步并保留已选音频，可直接再次「开始转换」；第 4 步返回第 3 步，会恢复之前的卷帘、BPM、拍号、S / 静音与播放头状态。所有回退都会停止正在进行的试听。

识别后端是开源 [MuScriptor](https://github.com/muscriptor/muscriptor)（Kyutai × Mirelo）。MuScriptor 是 Python/PyTorch 多乐器模型，不能链接进 Rust 二进制，所以其 MIT 许可的 Python 源码被 vendored 到 `third_party/muscriptor/`（commit `2d8f328`，PyPI 0.4.0），Rust 桌面版会在第一次点「开始转换」时自动启动它，不需要用户先手动运行后台。

- **第二步的选项**：`Selected` 页面在「开始转换」按钮上方新增两排 GPUI Kit `ToggleGroup` 分段控件（`toggle.rs` 的 `.segmented().single().outline()` + 每个 `Toggle` 的 `flex_1` 等宽）：第一排「运行设备」为 `CPU` / `GPU`，第二排「模型大小」为 `small` / `medium` / `large`；默认 `CPU` / `large`。选中项保存在 `AppConfig.ai_device` / `AppConfig.ai_model` 并写入 `config.ini` 的 `[General] AIDevice=` / `AIModel=`，点选后 `save_config_quiet` 落盘；已有旧配置缺字段时用 serde 默认值。点再次选中的段不会清空选择。
- **自动后台与可选常驻**：`src/app/ai_native.rs` 的 `ensure_backend(sender, model, device)` 在 `go-midi-ai` 工作线程内查找 `backend/muscriptor_server.py` 与 `.venv-muscriptor` 的 Python（环境变量或 exe 各级祖先目录），先尝试端口 8222，占用则选空闲端口，再用 `CREATE_NO_WINDOW` 启动 `backend/muscriptor_server.py --model <所选> --device <cpu|cuda> --parent-pid <桌面PID>`。`ensure_backend` 返回带 generation / 引用计数的 `BackendLease`，`run` 在同一次请求的整个 HTTP/SSE 生命周期持有它；请求成功、失败或被取消而返回时 lease 自动释放。若同一后台还有别的活动请求则保留；最后一个请求结束时读取全局 `KEEP_BACKEND_RESIDENT`（由 `AppView::new` 按配置初始化、设置页 Checkbox 通过 `set_ai_keep_backend_in_memory` 更新）：关闭时用 `taskkill.exe /PID <launcher> /T /F` 终止整个进程树并 `wait()`，随后清空 slot，模型内存（GPU 版实测可超过 3GB）随实际 Python 解释器退出而归还；勾选「转换完成后保留 MuScriptor 后台内存」时仅在 `active_requests` 归零而保留 slot 与 Python 进程，下次同模型/设备的转换直接健康复用（切换模型/设备时仍会先终止旧 generation 再按新选择启动）。取消勾选调用 `set_keep_backend_resident(false)` 并 `release_idle_backend()` 立即清理无活动请求的常驻后台；活跃中的请求在结束后按最新设置决定是否释放。退出桌面程序时 Python watchdog 仍会兜底结束常驻后台。Windows 的 venv `Scripts\python.exe` 是启动器，真实解释器是它约 1.17GB+ 的子进程；旧代码只 kill 启动器会留下子进程，现在 `terminate_backend_child` 杀整棵进程树，非 Windows 回退 `child.kill()`。启动期间界面显示「正在启动 MuScriptor <模型>（<设备>）本机后台并加载模型…」并轮询 `/health`（最长 900 秒）；失败附带 `%TEMP%\go-midi-muscriptor-backend.log` 尾部。GPU 选项未设 `GO_MIDI_MUSCRIPTOR_DTYPE` 时自动传 `--dtype float16`；CPU 不传 dtype。Python watchdog 在桌面进程异常退出时仍作为兜底。
- **模型权重与许可**：`backend/muscriptor_server.py` 与 `scripts/start-muscriptor.ps1` 默认 `--model large`，但现在的正常入口是第二步 Toggle（不再读取 `GO_MIDI_MUSCRIPTOR_MODEL` / `GO_MIDI_MUSCRIPTOR_DEVICE`）。模型权重不随仓库分发，large 约 5.5 GB，首次推理下载到 Hugging Face 缓存。GPU 与 CUDA PyTorch：本机 `.venv-muscriptor` 已切换为 Python 3.12 + `torch 2.11.0+cu128`；Scoop 的 Python 3.15 没有 CUDA wheel。`GO_MIDI_MUSCRIPTOR_DTYPE` 仍可覆盖 dtype。
- **传输**：上游 `/transcribe` 使用 multipart `file` + `detect_tempo=best-effort`，客户端用稳定 `X-Client-Id`；`progress` SSE 的 `completed/total` 驱动进度条，`transcription_complete.data` 的 base64 直接是 MuScriptor 生成的 MIDI；`detect_tempo` 为 `best-effort`。`backend/muscriptor_server.py` 在导入上游前把 `third_party/muscriptor` 插入 `sys.path`，直接使用 vendored `TranscriptionModel.load_model` 与 `create_app`，另加 `/go-midi/info` 和 CORS。音频只发送到本机后台（localhost），不发送外网；上游单次任务上限 15 分钟。
- **首次准备**：用户需在 <https://huggingface.co/MuScriptor/muscriptor-large> 接受 **CC BY-NC 4.0**（仅非商业用途）许可，创建 Hugging Face read token，设置 `HF_TOKEN` 或在仓库根/`dist` 的 `.env` 里写入；`.env` 已加入 `.gitignore`，后台启动时会自动读取。在新机器运行 `scripts/start-muscriptor.ps1 -SetupOnly` 创建 `.venv-muscriptor` 并安装 CPU PyTorch 与 vendored 源码；详见 [backend/README.md](../backend/README.md)。代码 MIT；模型权重不是 MIT，不在仓库内。
- **输出**：MuScriptor 是多乐器模型，MIDI 可能包含多个乐器音轨；原通用钢琴卷帘直接按 `midi.tracks` 展示、着色、S 独奏 / 静音与试听，不再强制压成两轨。解析 MuScriptor MIDI 后先调用 `MidiFile::remove_empty_tracks()` 移除所有 **0 音符**音轨（例如只有速度/拍号信息的空轨），同步删除 `notes_by_track` 对应项并把剩余音符的 `track_index` 重新编号；随后立即用清理后的音轨写盘。乐器颜色不再使用 4 色循环：`track_color(index, total)` 按当前保留的音轨总数在整个色相环上等距取色，并按序号轮换饱和度/亮度，相邻乐器不会拿到相同或相近的颜色。完成后 MIDI 写入配置目录上一层 `midishow/<源文件名> (AI).mid`（默认运行目录，重名会自动编号），保存列表后该路径写入播放列表并可在重启后继续播放。
- **Web 状态**：Web 端已停止维护；本仓库当前只维护并交付 Windows 桌面版。

## 试听模式（内置 MIDI 播放器）

播放控制栏「单音模式」右侧新增 **试听模式** 按钮（麦克风图标）。开启后按钮变为 Primary 黑色高亮：

- 点击正常的 **播放 / 暂停 / 继续 / 停止 / 上一曲 / 下一曲**、拖动进度条、倍速、AB 循环均有效，由现有播放引擎驱动一个内置 MIDI 试听播放器。
- 试听直接播放所选 MIDI 的**原始音符**（音高、时值、通道、力度、乐器音色、全部音轨），不经过键位映射、目标音域、移调和通道窗口，**不会向任何游戏窗口发送模拟按键**。
- 试听输出使用 Windows 自带的 MIDI 合成器 **Microsoft GS Wavetable Synth**（WinMM `midiOut`）。如果系统没有可用的 MIDI 输出设备，状态栏会提示开启失败；请先在 Windows 声音设置中启用该合成器。
- 切换试听模式会先停止当前演奏；暂停、停止、跳转、AB 循环回绕、重载曲目或退出时都会释放 MIDI 音符，避免音符卡住。试听模式不写入配置，重启后默认关闭。
- Microsoft GS Wavetable Synth 经 `MIDI_MAPPER` 同时只允许一个打开句柄。AI 调整页的预览开始前，如果主引擎的试听模式已开启，会先暂时关闭主试听输出，等 AI 预览暂停 / 自然结束 / 确认 / 切页并 `shutdown()` 预览引擎释放句柄后再自动恢复主试听模式；因此两者不会再互相占用导致「试听模式」开启失败。

![试听模式正在播放](preview-audition-playing.png)

## 界面说明

布局对应原版 C++ 界面，从上到下依次是：

- **播放列表**：用带文件夹图标的 GPUI Kit `Combobox` 原位下拉选择播放列表（展开后顶部有搜索栏，可按列表名过滤；每项显示文件夹图标、列表名与曲目数量），`新建`、`删除`、`重命名`；`导入文件`、`移除选中`、`清空列表` 与搜索框；曲目行支持左侧把手拖拽排序，双击曲目行或点击 `▶` 立即播放；**正在播放的曲目行其末尾按钮图标会切换为暂停，再次点击可暂停/继续**（暂停后图标恢复为播放，其它行仍为播放图标）。右键任意曲目行会弹出 GPUI Kit 上下文菜单，包含「重命名」和 danger 样式「删除」：「重命名」输入新的文件名（无需扩展名），会重命名磁盘文件并更新所有播放列表、当前载入路径、缓存及 AI 草稿路径；「删除」仅从当前播放列表移除，不删除磁盘文件。由 AI 音乐转 MIDI 生成并加入列表的曲目，会在标题（及原有数字编号 Tag）后显示浅绿底深绿字的「AI转换」Tag；生成时按绝对路径持久化到 `[AIGenerated]`，右键重命名会同步更新路径与标签，重启后仍保留。旧版生成且未记录来源的曲目会在启动或导入时回填：文件名含 `(AI)`，或内容与 AI 编辑器写出的标准编码逐字节一致（因此已改名的旧 AI 曲目也能识别）；联网下载的普通 MIDI 不会仅因同名被标记。由联网内容下载的曲目，文件名末尾的 `[数字]` 编号会在列表行中显示为歌名后面的 GPUI Kit **Tag**（`#EFF6FF` 浅蓝底、`#0369A1` 数字）；磁盘上的文件名保持原样。
- **播放控制**：`上一曲` / `播放·暂停` / `停止` / `下一曲`，竖分隔线，**倍速** 按钮（位于播放模式按钮之前，与播放模式按钮相同的默认白底样式 + `Gauge` 速度表图标，按钮文字为「倍速 当前值×」；点击弹出 Picker 菜单，提供 2.0×、1.5×、1.0×、0.5× 四档），播放模式按钮，带图标的 `单音模式 / 和弦分解` 按钮（单音模式为单音符 `Music2`，和弦分解为双音符 `Music`），`试听模式`（开启后通过内置 MIDI 播放器试听所选曲目，不向游戏发送按键）。
- **进度条**：GPUI Kit `Slider`，左键点击或拖动跳转；**右键依次设置 A 点、B 点，第三次右键清除**。设置后进度条上方显示红色 ▼（A）与绿色 ▼（B），两箭头之间是浅黄色循环区域；已有 A/B 时可右键按住箭头拖动调整。
- **底部工具栏**：用单个无标题的 GPUI Kit `GroupBox` 做横向圆角白底条（白底、浅灰细边框、8px 圆角、轻阴影），内部从左到右以竖分隔线分为四段：`加载键位` / `保存键位` / `重置键位` → **音域** 只读数值（无滑块、无设置控件） → **延迟补偿** NumberInput → `定时` 标签 + 定时输入框 + `定时 / 取消定时` 按钮 → NTP 时钟（点击立即同步）。最右端在弹性留白之后是独立按钮式 Toggle（始终靠右）：未展开显示「打开通道」+向下箭头，展开后显示「收起通道」+向上箭头；当前键位名放在「加载键位」按钮的悬停提示里，文件名信息在状态栏。
- **目标音域与倍速**：目标音域位于底部横向工具栏的「音域」段，**仅显示当前范围**（`音域` 11px 标签 + `48 ↔ 84` 11.5px Consolas 读数），不再显示 Range Slider、滑块或任何设置入口。数值仍由 `config.pitch_min/pitch_max` 驱动，并随当前键位预设自动更新（FF14 为 48–84，燕云十六声为 48–83）；范围 0–127，且只影响智能移调范围。它与延迟补偿之间显示竖分隔线。**倍速已移至播放控制行的「下一曲」之后、「播放模式」按钮之前（中间有竖分隔线），以按钮 + Picker 菜单呈现**：按钮同播放模式按钮的样式，带 `Gauge` 速度表图标，文字为「倍速 当前值×」；菜单标题「播放倍速」，四档为 2.0× / 1.5× / 1.0× / 0.5×，当前档带 ✓。选择后立即更新按钮文字、调用 `engine.set_speed` 并保存 `Speed` 配置。
- **延迟补偿**：位于底部横向工具栏中音域段的右侧（两者之间用竖分隔线隔开），使用 GPUI Kit `NumberInput` 浅灰圆角、无边框外观（`− 数值 +`，单位 `ms`，步进 10，只作用于定时播放），左侧标签同为 11px 半粗体。当前文件名显示在底部状态栏右侧、BPM 之前。
- **通道折叠控制**：底部工具栏最右端是带状态文字的 GPUI Kit `Toggle`（`bg(SURFACE_2)` 浅灰底 + 圆角）：文字前有 `SlidersHorizontal` 通道图标；未展开时为「打开通道」+ `ChevronDown`，展开后为「收起通道」+ `ChevronUp`。`checked(self.channels_expanded)`、`on_click` 写入 `channels_expanded` 并刷新，驱动 `Collapsible` 的 `open` 状态。按钮前使用 `div().flex_1()` 弹性留白推至右边缘，因此无论窗口宽度如何变化都保持在最右端。
- **单行紧凑通道条（动态数量 = 可播放音轨数 + 1，2 列排列，每条约 36px）**：`通道1` 固定为 **全部音轨通道**（音轨下拉显示「全部音轨」）；`通道2` 起按 MIDI 真实顺序依次绑定每条非空音轨。每条从左到右是 `通道N` 启用按钮、目标窗口 `Combobox`、浅灰圆角 `NumberInput` 手动移调（`− 数值 +`，默认宽 96px）、音轨 `Combobox` 下拉。所有通道位于可折叠区域中，不再使用摘要行或二级配置弹层；所有通道的「自动」按钮已移除。展开区限制为 168px 高，通道更多时可在区域内滚动。
  - 点击 `通道N` 启用/停用通道（启用时按钮为 Primary 黑色，停用时整条变淡）；未启用的通道不会发声。
  - 点击目标窗口 Combobox 在原位展开带图标的窗口列表（含搜索栏）；点击音轨 Combobox 在原位展开「全部音轨」与该曲目各音轨（名称 + 音符数）。**音符数为 0 的空音轨（例如只包含速度/拍号信息的轨道）仍会出现在下拉列表中，但整行显示为灰色且不可选**；可选项仍保留实际 MIDI 音轨编号与索引映射，不会错位。
  - 手动移调范围 `−24…+24`，使用浅灰圆角样式的 NumberInput。界面不再有「自动」按钮；智能八度移调仍由配置项 `AutoTranspose` 控制（默认 `1`，可在 `config.ini` 中设为 `0` 关闭）。
- **状态栏**：左侧提示与操作反馈；右侧依次是当前文件图标/文件名（截断至固定宽度）、`BPM: bpm | 拍号` 与管理员权限入口。

## 功能清单

### MIDI 与播放

- Format 0 / Format 1 MIDI 解析，支持多音轨、变速（Set Tempo）、拍号、SMPTE 时基、running status、同音重叠与 Note On 0 力度。
- 播放 / 暂停 / 继续 / 停止 / 左键拖动跳转 / 倍速（Picker 菜单 `2.0×`、`1.5×`、`1.0×`、`0.5×` 四档）。
- **试听模式**：使用 Windows 自带的 MIDI 合成器在软件内试听所选 MIDI 的原始音符；关闭后恢复向游戏窗口发送按键。
- 5 种播放模式：`单曲播放`、`单曲循环`、`列表播放`、`列表循环`、`随机播放`。
- 演奏结束后按当前模式自动切歌或停止；坏文件/缺失文件会自动跳过。
- 单线程播放引擎负责所有按键的发送与释放，使用 1 ms 系统定时精度、高线程优先级与尾段自旋，避免 UI 与播放线程之间「刚释放又按下」的竞态。
- 配置热更新、暂停、跳转、停止时都会先释放当前按住的键；停止还会释放常见修饰键，防止卡键。

### 多通道与智能移调

- **动态通道数量**：加载含 N 个可播放（非空）音轨的曲目时显示 **N + 1** 个通道——`通道1` 为全部音轨通道（`Track=None`），`通道2…N+1` 按 MIDI 真实轨道顺序一一绑定到各非空音轨；未载入曲目时只显示 1 个全部音轨通道。每个通道都有启用开关、目标窗口、音轨（`全部音轨` 或指定轨道）、NumberInput 手动半音移调；界面不提供自动移调开关，`AutoTranspose` 配置默认开启。未启用的通道不会发声。
- 加载另一首曲目时会按新曲目的可播放音轨重新分配通道并自动设置各自的 Track；重复载入当前同一首不会重置。通道配置数组只保留并延长，曲目变短时多余通道仅隐藏且**不送入播放引擎**，切回较长曲目或更多曲目时复用已保存的窗口/移调等设置；为新增通道补位时默认停用并继承通道 1 的目标窗口。0 音符空音轨仍会显示在音轨下拉中（灰色不可选），但不参与通道数量。
- 「全部音轨」自动跳过第 10 通道（零基 9）打击乐；特定音轨可以单独播放任意非空轨道。0 音符的空音轨会在下拉中置灰显示但不可选；可选项仍对应 MIDI 的真实轨道号。
- 智能移调：按 `√时值 × 力度` 构建音高直方图，对最高音做偏态自适应的加权保护，再以音域中心的高斯权重选择最佳八度（`-48…+48` 半音中的八度选择）。
- 所有通道都关闭时保持静音（比原版更安全，不会「全部禁用后改发默认通道」）。
- 已选择但暂时找不到的窗口会标记为「等待窗口恢复」；该通道的音符暂时丢弃，不会误发到前台。窗口每 3 秒自动重新匹配（句柄 → PID + 标题 → 标题 + 进程名）。

### 键盘模拟

- 无目标窗口时：`SendInput` 批量发送到当前前台窗口。
- 有目标窗口时：`PostMessage` 发送 `WM_KEYDOWN / WM_KEYUP` 或客户区鼠标消息，不抢焦点。
- 键位支持：
  - 普通键：字母、数字、`[ ] \ ' - = + / , . ; \``、`enter`、`del`、空格、Tab、Esc、方向键、F1–F12、数字小键盘等。
  - 修饰后缀：`+` = Shift，`-` = Ctrl，`*` = Alt（可叠加，例如 `q+-`）。
  - 鼠标修饰：`lmb` / `mmb` / `rmb` 可作为修饰，也可直接作为主键（例如 `LMB*` 表示 Alt + 鼠标左键）。
- 全局 `F12` 热键：播放 / 暂停（不要求本程序窗口处于前台）。如果被其它程序占用，界面会显示「F12 被占用」，不会闪退或阻塞播放。

### 键位映射

- 内置两套预设：
  - **FF14 默认键位**：37 个映射，覆盖 MIDI 48–84。
  - **燕云十六声**：36 个映射，覆盖 MIDI 48–83，使用 Shift / Ctrl 修饰。
- 点击 **加载键位** 可切换内置预设、已导入的自定义方案，或从 TXT 文件导入。
- **保存键位** 将当前映射导出为 UTF-8（带 BOM）的 `keymap.txt`，**重置键位** 恢复 FF14 默认预设。
- 导入兼容 UTF-8、UTF-16、GB18030/GBK、Big5、Shift-JIS、Windows-1252 等文本编码。
- 文本格式兼容原版：

```text
# 每条映射一行；支持音名或 MIDI 编号
C4: q
D4 = w
音符 64 (E4)：e
F4    r
音符 66 (F#4): t
67: g-
68: h*
127: LMB*
```

导入的自定义键位与编辑产生的方案保存在 `keymaps/` 目录中，下一次启动会自动列出；内置方案始终可以恢复。

### 播放列表

- 多播放列表：新建（自动去重命名）、删除、重命名。有多个列表时删除会移除当前列表；**若只剩最后一个播放列表，删除时会清空它的曲目并把名称重置为「默认列表」**（不会删除磁盘文件，也不会留下 0 个列表）。
- 批量导入 MIDI，重复路径自动去重；按文件名或路径搜索。
- 列表内拖拽排序并即时保存；行内 `▶` 直接播放，垃圾桶图标移除单首；`移除选中` / `清空列表`（清空只移除列表项，不删除磁盘文件）。
- 单击曲目行只载入（不自动播放）；**双击任意曲目行**会载入该曲目并**强制从 00:00 开始播放**。即使这首歌已暂停在中间或正在播放，双击也会重新从开头播放，而不是从上次记录的位置继续；AB 循环点保留。
- 每行末尾的圆角按钮显示该曲目的播放状态：正在播放的行显示暂停图标（悬停提示「暂停」），点击该按钮会暂停当前曲目并恢复为播放图标；再次点击从暂停位置继续。非当前播放行仍显示播放图标，点击会载入并播放对应曲目。
- 播放列表、当前列表及曲目路径保存在配置文件中。

### AB 点循环

- 在进度条上右键：
  1. 第一次右键设置 A 点，进度条上方出现红色 ▼ 标记；
  2. 第二次右键设置 B 点（两次点击的时间会自动按先后排序），两个箭头之间出现浅黄色循环区域，并立即从 A 点开始循环；
  3. 已有 A/B 时，在 A 或 B 箭头附近按住右键拖动可调整对应标记；A 点显示红色 ▼，B 点显示绿色 ▼；
  4. 在远离两个箭头的位置第三次右键清除循环点。
- 循环由播放引擎按虚拟播放时间精确处理，避免 UI 轮询造成的时间越界；`B` 可以等于曲目结尾。
- 停止会保留 AB 区间，下一次播放自动进入该循环区域；切换曲目或清空当前曲目会清除 AB 点。

### NTP 与定时播放

- 使用 SNTP（UDP 123）向 `ntp.aliyun.com`、`ntp.tencent.com`、`cn.pool.ntp.org`、`pool.ntp.org` 同步，多服务器多采样并按往返延迟加权。
- 启动时自动同步，此后每 10 分钟重新同步；底部 NTP 胶囊可点击立即同步。
- NTP 只校准应用内部时间，不修改 Windows 系统时钟；同步失败时退回系统时间并给出提示。
- 定时播放：在底部输入本地时间 `HH:MM:SS`（也支持 `MM:SS`），点击 `定时`。程序会在下一次到达该时间时从曲首自动开始播放当前曲目；已经过去的时间会安排到次日。定时任务可随时 `取消定时`。
- **延迟补偿**（底部横向工具栏，位于音域段右侧，`NumberInput` 范围 0–60000 ms、每步 10 ms，值旁显示 `ms`）：只影响定时播放，通过提前触发抵消游戏内网络延迟；使用 GPUI Kit 浅灰无边框 NumberInput 外观（两端为 − / +），标签为 11px 半粗体。它与目标音域之间用竖分隔线隔开。

### 配置与命令行

- 默认配置文件为可执行文件同目录的 `config.ini`，自动保存；键位文件位于同目录的 `keymaps/`。
- 支持直接打开 MIDI 文件：`GO_MIDI-Rust.exe "D:\Music\曲子.mid"`；如果不在播放列表中会自动加入。
- 主要 INI 分组：

```ini
[General]
FormatVersion=4
WindowWidth=1080
WindowHeight=660
PlayMode=single            ; single / single-loop / list / list-loop / random
Decompose=0
Speed=1
LatencyCompMs=0
PitchMin=48
PitchMax=84
Keymap=builtin:ff14        ; builtin:ff14 / builtin:yys / keymaps/xxx.txt
CurrentPlaylist=0
LastFile=D:\Music\曲子.mid

[Channel_0]
Enabled=1
AutoTranspose=1
Transpose=0
Track=-1                   ; -1=全部音轨；否则为零基轨道号
WindowTitle=燕云十六声
WindowPID=1234
ProcessName=YYS.exe

[Playlists]
Count=1
CurrentIndex=0

[Playlist_0]
Name=默认列表
FileCount=1
File_0=D:\Music\曲子.mid
```

`WindowPID` 与 `WindowTitle` 在启动时用于重新定位窗口；窗口句柄本身不会写入文件。

### 开发/测试用环境变量

| 变量 | 作用 |
|---|---|
| `GO_MIDI_CONFIG_DIR` | 使用指定目录读写 `config.ini` 与 `keymaps/`（可用于便携运行或测试隔离） |
| `GO_MIDI_DISABLE_INPUT=1` | 完整运行引擎但不实际注入键盘；用于安全地验证播放/进度/定时 |
| `GO_MIDI_NO_ELEVATE=1` | 发布版跳过启动时的自动 UAC 提权（仍可在状态栏点击「标准权限 · 点击提权」） |

## 应用图标

应用使用指定的深蓝圆角音符 + 声波图标：`app.ico` 内包含 16 / 24 / 32 / 48 / 64 / 128 / 256 七种尺寸（透明圆角外边缘），`app.rc` 以资源 ID `1` 嵌入，`build.rs` 通过 `embed-resource` 在编译时写入 exe；GPUI 的 Windows 窗口类会从资源 ID 1 读取标题栏/任务栏图标。`assets/app-icon-256.png` 是同一图标的 256px 预览资源。

## 构建（Windows 10/11 64-bit）

前置要求：

- Rust stable（本版使用 Rust 1.101 构建，Edition 2024；GPUI Kit 当前依赖图要求 Rust 1.100+）
- Visual Studio 2022 Build Tools，含 **Desktop development with C++**（MSVC + Windows SDK）
- CMake 在 `PATH` 中

```powershell
# 单元测试（39 项）
cargo test

# 开发运行
cargo run

# 发布构建
cargo build --release
# 产物：target\release\GO_MIDI-Rust.exe
```

发布构建启用 thin LTO、单代码单元与符号裁剪。发布版启动时会自动调用 `ShellExecuteW("runas")` 请求管理员权限；调试构建不自动提权，状态栏会显示「标准权限 · 点击提权」。

生成示例 MIDI：

```powershell
python scripts/generate_samples.py
```

示例文件都是本项目原创、无版权顾虑的旋律，用于验证多轨、变速、和弦与 AB 循环：

- `samples/星河练习曲.mid`：Format 1，5 个音轨，96→104 BPM，含旋律/和弦/贝斯/打击乐。
- `samples/晨光即兴曲.mid`：Format 0，单轨，112→120 BPM。

## Web 版（WebAssembly）

Web 版使用同一套 GPUI Kit 组件、布局和主题，渲染在浏览器 `<canvas>` 上。产物位于仓库上级目录的 `dist/web/`。

在仓库的上一级目录执行：

```powershell
python -m http.server 4173 --bind 127.0.0.1 --protocol HTTP/1.1 --directory dist/web
```

然后打开 <http://127.0.0.1:4173/>。`--protocol HTTP/1.1` 不能省略；Windows 上 Python 3.12 默认的 HTTP/1.0 模式实测会在约 12 MB 处重置 WASM 下载。

重新构建：

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
powershell -ExecutionPolicy Bypass -File scripts/build-web.ps1
```

Web 版支持**本地 MIDI 导入、真实播放进度、MidiShow 在线搜索/下载和 AI 音乐转 MIDI**：点击「导入文件」可选择 `.mid` / `.midi` 文件，曲目会按实际 MIDI 元信息加入列表；点击播放后时间、进度条与状态按真实时间（乘以倍速）推进，支持暂停/继续/停止、点击进度条跳转、AB 循环和自然结束。打开「试听模式」后，试听事件通过浏览器 WebAudio 振荡器合成发声。切换到「联网内容」可搜索 MidiShow 曲库，下载到所选播放列表并直接载入播放。顶部「音频转MIDI」允许上传 MP3 / WAV / OGG / FLAC / M4A 音频，发送到本机 MuScriptor 后台识别音符与乐器，完成后通过下拉菜单选择要加入的播放列表；运行 Web 版前也需先启动 MuScriptor 后台。普通模式只推进界面与状态，不会向游戏窗口发送任何按键。Windows 窗口枚举与按键注入、全局 F12、键位导入/导出与 NTP 仍不可用；导入、下载和 AI 生成的文件及设置不会写入磁盘，刷新后恢复默认。详见 [`web/README.md`](../web/README.md)，截图见 [`docs/preview-web.png`](preview-web.png)。

![GO_MIDI! WebAssembly 版](preview-web.png)

## 项目结构

```text
GO_Midi-Rust/（仓库根目录）
├── Cargo.toml / Cargo.lock
├── build.rs                   编译时嵌入图标资源
├── app.ico / app.rc           多尺寸应用图标与资源脚本
├── assets/                    图标预览资源
├── backend/                   MuScriptor 本地 HTTP 桥接、依赖与模型许可说明
├── web/                       index.html、main.js、OFL 字体与 Web 说明
├── samples/                   原创示例 MIDI
├── scripts/build-web.ps1      wasm32-unknown-unknown + wasm-bindgen 构建脚本
├── scripts/generate_samples.py
├── docs/                      界面截图
├── src/
│   ├── main.rs                应用入口、窗口与自动提权
│   ├── lib.rs                 库入口（桌面与 WASM 的共享模块）
│   ├── web.rs                 wasm-bindgen 启动、内嵌字体与 WebAssets
│   ├── theme.rs               色板、字体、8px 圆角控件 / 14px 卡片
│   ├── app/
│   │   ├── mod.rs             应用状态与交互逻辑（播放列表、通道、定时、AB…）
│   │   ├── ai_native.rs       Windows 端 MuScriptor HTTP/SSE 客户端
│   │   ├── online.rs          MidiShow 搜索结果、下载与已下载匹配
│   │   └── render.rs          单页 GPUI Kit 界面（不依赖页面切换）
│   └── core/
│       ├── audition.rs        Windows MIDI 合成器试听输出
│       ├── audition_web.rs    Web 试听安全占位
│       ├── midi.rs            MIDI 解析与 TempoMap
│       ├── keymap.rs          键位解析 / 保存、FF14 与燕云预设
│       ├── planner.rs         多通道事件规划、智能八度、冲突消解、和弦分解
│       ├── engine.rs          播放线程、暂停/继续/AB/定时/完成序列
│       ├── platform.rs        Win32 窗口枚举、SendInput / PostMessage
│       ├── platform_web.rs    Web 窗口 / 键盘安全占位
│       ├── hotkey.rs          全局 F12（RegisterHotKey）
│       ├── hotkey_web.rs      Web 全局热键安全占位
│       ├── ntp.rs             SNTP 客户端与加权聚合
│       ├── config.rs          INI 配置、播放列表
│       └── util.rs            编码识别、时间格式化
└── tests 位于各模块内（#[cfg(test)]）
```

## 迁移对照

| 原 C++ 模块 | Rust 模块 | 说明 |
|---|---|---|
| `MidiParser.cpp` | `core/midi.rs` | 以 `f64` 秒替代 `float`，修正 SMPTE 29.97 处理，完整边界检查 |
| `PlaybackEngine.cpp` | `core/planner.rs` + `core/engine.rs` | 规划与调度分离；AB 循环、自然结束移入引擎 |
| `KeyboardSimulator.cpp` | `core/platform.rs` | 批量 SendInput、PostMessage 双路径；统一在播放线程释放 |
| `KeyManager.cpp` | `core/keymap.rs` | 兼容文本格式与编码；支持鼠标主键（如 `LMB*`） |
| `PlaylistManager.cpp` | `core/config.rs` + `app/mod.rs` | 修复原版拖拽排序不持久化、多列表索引错位问题 |
| `NtpClient.cpp` | `core/ntp.rs` | 响应校验、超时/多服务器与延迟加权；不写系统时钟 |
| `Logger.cpp` | — | 界面状态栏直接显示操作反馈；不写隐式日志文件 |
| `MainFrame.cpp` / 自定义控件 | `app/render.rs` + `theme.rs` | 单页布局、统一圆角矩形；主界面交互由 GPUI Kit 的 Button / Input / Slider 组件提供，不自绘控件 |

## 相对原版的改动与安全说明

- **全部通道禁用 = 静音**：原版会在所有通道禁用时偷偷使用默认通道继续发键；本版保持静音，并在界面提示。
- **不粘键**：暂停、跳转、停止、切歌、修改通道/键位时先抬起当前按住的键；播放线程是唯一发送者。
- **真正的引擎级 AB**：不再靠 100 ms 的 UI 定时器追赶，不会越过 B 点继续触发一串音符。
- **拖拽排序真的保存**：列表顺序直接写入 `config.ini`，搜索视图下也不会误删。
- **定时播放不会暂停正在播放的歌**：到达目标时间后从曲首开始播放当前曲目；未同步时给出提示而不会假称已同步。
- **按键优先级**：通道启用后若选择了暂时离线的目标窗口，该通道的音符会被丢弃并显示「等待窗口恢复」，不会误发到前台。

需要如实说明的边界：

- 仅支持 Windows 10/11 64-bit（窗口句柄、按键注入、UAC 都是 Win32 能力）。
- 使用 `PostMessage` 时，部分采用 Raw Input / DirectInput 的游戏可能不接受窗口消息；此时选择「未选择」改用 `SendInput` 并保持游戏在前台，或使用管理员权限运行。
- 全局 F12 使用系统 `RegisterHotKey`；若其它软件占用了 F12，本版会提示「F12 被占用」，页面上的播放按钮始终可用。
- 自动提权通过系统 UAC 完成；拒绝 UAC 后本次启动结束。如只需要标准权限，可在启动前设置 `GO_MIDI_NO_ELEVATE=1`。
