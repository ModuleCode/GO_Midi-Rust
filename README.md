
discord社区
https://discord.gg/A3Q68VNbF

# GO_MIDI! · Rust Studio

面向游戏自动演奏的 MIDI 工具。读取 MIDI 文件，把音符按游戏键位映射成键盘/鼠标消息，自动发送到游戏窗口，例如《燕云十六声》的自动弹琴。

本项目是原 [GO_Midi](https://github.com/qr-rp/GO_Midi)（C++17 + wxWidgets）的 **Rust + GPUI Kit** 重构版。界面沿用单页布局，采用 GPUI Component 风格的浅色中性配色：白底、细灰边框、黑灰主操作色，以及统一的圆角矩形控件。

![GO_MIDI! 演奏界面](docs/preview.png)

> 上图：载入曲目后的主界面，包含可拖动、最小化、最大化和关闭的 Windows 原生标题栏；播放列表「删除」及曲目行移除按钮统一使用垃圾桶图标。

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

顶部使用 GPUI Kit `TabBar` 提供两个标签页：

- **当前内容**：原来的本地播放列表与演奏控制界面，保持原有全部功能。
- **联网内容**：搜索并下载 MidiShow 在线曲库的 MIDI。输入曲名、作者或关键词后按 Enter 或点「搜索」；结果列表显示曲名、作者、时长、下载量、音轨数与文件大小，每页 20 条并支持上一页/下一页。点击某行的「下载」会弹出一个 GPUI Kit **播放列表 Picker**（`DropdownMenu` / `PopupMenu`）：菜单列出当前软件的所有播放列表与曲目数，并用 ✓ 标记当前播放列表；点击目标列表后开始下载，MIDI 保存到配置目录的 `midishow/<曲名> [<id>].mid` 并加入所选的播放列表。选择当前播放列表时仍会自动载入（之后切回「当前内容」即可播放）；选择其它列表时只加入目标列表并 Toast 提示，当前列表和已载入曲目不改变。**若搜索结果对应的 MIDI 已存在于任意播放列表中，该行右侧不再显示「下载」，而是显示绿色「✓ 已下载」标记**（优先匹配文件名末尾精确的 MidiShow ID；只有文件名**没有**数字编号时，才按归一化标题匹配手动导入的同名曲目——带不同编号的同名曲目不会互相标记）。点击「✓ 已下载」会切回「当前内容」、跳到对应播放列表，并选中/载入该曲目（不自动播放）。

> **接口说明**：`www.midishow.com` 当前不提供公开 JSON API，并会对程序 HTTP 请求返回 Cloudflare 403。因此联网内容通过社区公开中转服务 `https://midishow.tdgzs.top` 的 `/api/search`、`/api/fetch` 获取 **midishow.com 曲库**的搜索结果与文件；界面底部也标注了数据来源。中转服务有每日下载额度限制，额度用尽时会显示服务端返回的错误。

![联网内容：MidiShow 搜索结果与已下载标记](docs/preview-online-search.png)

![点击下载后选择目标播放列表](docs/preview-download-playlist-picker.png)

## 试听模式（内置 MIDI 播放器）

播放控制栏「单音模式」右侧新增 **试听模式** 按钮（麦克风图标）。开启后按钮变为 Primary 黑色高亮：

- 点击正常的 **播放 / 暂停 / 继续 / 停止 / 上一曲 / 下一曲**、拖动进度条、倍速、AB 循环均有效，由现有播放引擎驱动一个内置 MIDI 试听播放器。
- 试听直接播放所选 MIDI 的**原始音符**（音高、时值、通道、力度、乐器音色、全部音轨），不经过键位映射、目标音域、移调和通道窗口，**不会向任何游戏窗口发送模拟按键**。
- 试听输出使用 Windows 自带的 MIDI 合成器 **Microsoft GS Wavetable Synth**（WinMM `midiOut`）。如果系统没有可用的 MIDI 输出设备，状态栏会提示开启失败；请先在 Windows 声音设置中启用该合成器。
- 切换试听模式会先停止当前演奏；暂停、停止、跳转、AB 循环回绕、重载曲目或退出时都会释放 MIDI 音符，避免音符卡住。试听模式不写入配置，重启后默认关闭。

![试听模式正在播放](docs/preview-audition-playing.png)

## 界面说明

布局对应原版 C++ 界面，从上到下依次是：

- **播放列表**：用带文件夹图标的 GPUI Kit `Combobox` 原位下拉选择播放列表（展开后顶部有搜索栏，可按列表名过滤；每项显示文件夹图标、列表名与曲目数量），`新建`、`删除`、`重命名`；`导入文件`、`移除选中`、`清空列表` 与搜索框；曲目行支持左侧把手拖拽排序，双击曲目行或点击 `▶` 立即播放；**正在播放的曲目行其末尾按钮图标会切换为暂停，再次点击可暂停/继续**（暂停后图标恢复为播放，其它行仍为播放图标）。由联网内容下载的曲目，文件名末尾的 `[数字]` 编号会在列表行中显示为歌名后面的 GPUI Kit **Tag**（`#EFF6FF` 浅蓝底、`#0369A1` 数字）；磁盘上的文件名保持原样。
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

Web 版支持**本地 MIDI 导入、真实播放进度和 MidiShow 在线搜索/下载**：点击「导入文件」可选择 `.mid` / `.midi` 文件，曲目会按实际 MIDI 元信息加入列表；点击播放后时间、进度条与状态按真实时间（乘以倍速）推进，支持暂停/继续/停止、点击进度条跳转、AB 循环和自然结束。打开「试听模式」后，试听事件通过浏览器 WebAudio 振荡器合成发声。切换到「联网内容」可搜索 MidiShow 曲库，下载到所选播放列表并直接载入播放（下载文件同样只保存在页面内存中）。顶部第三个 Tab「AI相关内容」当前为占位页，后续可接入 AI 功能。普通模式只推进界面与状态，不会向游戏窗口发送任何按键。Windows 窗口枚举与按键注入、全局 F12、键位导入/导出与 NTP 仍不可用；导入/下载的文件和设置不会写入磁盘，刷新后恢复默认。详见 [`web/README.md`](web/README.md)，截图见 [`docs/preview-web.png`](docs/preview-web.png)。

![GO_MIDI! WebAssembly 版](docs/preview-web.png)

## 项目结构

```text
GO_Midi-Rust/（仓库根目录）
├── Cargo.toml / Cargo.lock
├── build.rs                   编译时嵌入图标资源
├── app.ico / app.rc           多尺寸应用图标与资源脚本
├── assets/                    图标预览资源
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

## 更新记录

### 2027-01-01：双 Tab、MidiShow 联网搜索、已下载标记与试听模式

本轮更新把界面从「本地播放列表 + 自动演奏」扩展为「在线找歌 → 下载管理 → 本机试听 → 游戏演奏」的完整流程。

#### 1. 顶部双 Tab（GPUI Kit `TabBar`）

- 在标题栏下方最顶部新增 GPUI Kit `TabBar`，包含 **当前内容** 与 **联网内容** 两个标签，使用 Underline 变体与 `Size::Medium`；当前选中的标签有下划线并随点击切换。
- **当前内容** 是原来的本地界面：播放列表、播放控制、进度条、倍速/目标音域、延迟补偿、通道设置、定时与状态栏全部保留，原有功能不变。
- **联网内容** 是新增的 MidiShow 搜索页，不再显示本地播放列表，但仍共享底部状态栏（BPM、权限、操作提示）。
- 默认激活「当前内容」；页签选择不写入配置，重启后默认回到当前内容。切换页签不会停止正在进行的播放，也不会修改当前播放列表或配置；切回当前内容后状态保留。

#### 2. MidiShow 在线搜索

- 搜索框位于联网内容页顶部，占位提示为「搜索 MidiShow 的 MIDI、作者…」；按 Enter 或点击 **搜索** 发起查询。空关键词会提示输入；请求进行中按钮显示「搜索中…」并暂时禁用，避免重复提交。
- 搜索在后台线程中请求，界面线程通过 `mpsc` 通道取回结果，每 33ms 的 UI 轮询处理一次；网络请求不会阻塞界面。返回时校验请求序号，旧请求的结果不会覆盖新搜索。
- 结果列表使用白色卡片，每行从左到右显示序号、曲名、作者、时长、下载量、音轨数、文件大小，以及右侧操作按钮；缺失的作者/元数据显示为「未知作者」或 `?`，不会让整页解析失败（中转接口的评分等字段可能返回 `null`，已做兼容）。
- 每页 20 条；状态行显示当前关键词、页码与结果数量；有上一页/下一页和页码，只有本页返回 20 条时才启用下一页。
- 联网内容页为空、搜索中、无结果、请求失败各有独立占位状态；服务端返回的 HTTP 错误、额度错误或解析错误会显示为页面内错误。
- 点击某行的 **下载** 后，后台先请求 `POST /api/fetch` 获取文件地址，再 GET 下载；校验文件以 `MThd` MIDI 文件头开头后，保存到配置目录旁的 `midishow/<清洗后的曲名> [<MidiShow id>].mid`（最多 60 个字符，过滤 Windows 非法文件名字符）。下载完成后自动加入**当前播放列表**并载入到播放器，状态栏提示「已下载并加入当前播放列表：…」；切换回当前内容即可看到已载入的曲目。
- 联网内容的页面底部常驻数据来源说明。

> **关于数据接口**：`www.midishow.com` 当前没有公开 JSON API，且直接对程序发起 HTTP 请求会返回 Cloudflare 403（实测搜索页 `/search/result` 为「Just a moment…」）。因此客户端实际通过社区公开中转服务 `https://midishow.tdgzs.top` 的 `/api/search` 与 `/api/fetch` 读取 **midishow.com 曲库**的搜索结果和文件。该中转有每日下载额度限制，额度用尽时会显示服务端错误；这一限制与「不是官方 API」的事实已在界面底部和本 README 中明确标注。

#### 3. 已下载标记

- 搜索结果若已存在于**任意播放列表**（不只是当前列表），该行右侧的「下载」按钮会替换成可点击的 **✓ 已下载** 按钮，避免重复下载；**点击它会切回「当前内容」、跳到对应播放列表，并选中/载入该曲目（不自动播放；列表会自动滚动到该行）**。
- 匹配规则按优先级：
  1. **MidiShow ID 后缀**：检查播放列表文件名（去掉扩展名）是否以 ` [<id>]` 结尾，例如 `雪的梦幻 Snow dreams [15025].mid`；大小写不敏感；
  2. **标题回退匹配（仅无编号文件）**：只对文件名**没有** ` [数字]` 后缀的手动导入文件，把标题去掉 `.mid`/`.midi`、转小写并只保留字母数字后比较。**文件名带编号但编号与当前结果不一致时，绝不按标题回退**——例如 `我的世界 [131478].mid` 不会被当作另一个同名结果 `我的世界 [159745]` 的已下载文件。
- 标记在渲染时根据当前配置实时计算：下载成功加入播放列表后立即出现；从播放列表移除对应曲目后，回到联网内容页会重新显示「下载」。
- 标记复用 GPUI Kit 的 `Button`（`Size::Medium`、`IconName::Check`、`label("已下载")`），**高度、圆角、字体和内边距与「下载」按钮完全一致**；背景和边框为 `#D3F3DF`，文字与图标为深绿色 `#0F766E`。按钮带「点击跳到所在播放列表并选中这首曲目」tooltip，通过 `on_click` 调用跳转逻辑。
- **播放列表编号 Tag**：文件名末尾的 MidiShow 编号不再直接显示在歌名末尾的方括号里，而是提取为纯数字 GPUI Kit `Tag`，紧跟在**歌名后面**。Tag 使用 `Size::Small`、6px 圆角、半粗体数字，背景和边框为 `#EFF6FF`，文字为 `#0369A1`；无编号的本地曲目保持原样。只改变显示：磁盘文件名、搜索匹配与「已下载」的 ID/标题回退匹配继续使用原文件名；拖拽浮层显示去掉编号后的歌名。

![播放列表：歌名后的编号 Tag](docs/preview-number-tag.png)

#### 4. 试听模式（内置 MIDI 播放器）

- 在播放控制栏「单音模式」右侧新增 **试听模式** 按钮（麦克风图标），使用 GPUI Kit Medium 按钮；关闭时为普通 Default 样式，开启时为 Primary 黑色高亮。悬停提示可查看说明。
- 开启试听模式后，正常的 **播放 / 暂停 / 继续 / 停止 / 上一曲 / 下一曲**、进度条拖动、倍速、AB 循环、列表自动切歌与 F12 全局热键都驱动内置 MIDI 试听播放器。
- 试听直接播放所选 MIDI 的**原始音符事件**：全部音轨、原音高、时值、通道、力度和 Program（乐器音色）；不经过键位映射、目标音域、移调和通道窗口，**不会向任何游戏窗口发送模拟按键**。
- 音频输出使用 Windows 自带的 **Microsoft GS Wavetable Synth**（WinMM MIDI 输出），不需要外部播放器。打开 MIDI 设备失败时状态栏会给出错误并关闭试听状态，方便检查系统是否启用了 MIDI 合成器。
- 暂停、停止、跳转、AB 回绕、重载曲目、列表切歌、自然结束和退出时会复位 MIDI 输出并清空正在发声的音符，避免卡音；播放速度/AB 循环/定时等由现有播放引擎时间轴统一驱动。
- 切换试听模式会先停止当前演奏并提示，避免在演奏和试听之间中途切换；试听模式不写入配置，重启后默认关闭。

#### 5. 主要实现位置

| 内容 | 文件 |
|---|---|
| 双 Tab 界面、联网内容页、已下载标记外观 | `src/app/render.rs` |
| 联网搜索状态、后台请求、下载入列表、试听模式开关 | `src/app/mod.rs` |
| MidiShow 接口请求、结果解析、下载、已下载匹配 | `src/app/online.rs` |
| Windows MIDI 合成器输出（打开/发送/复位/关闭） | `src/core/audition.rs` |
| 试听事件生成、播放线程与试听/按键输出切换 | `src/core/engine.rs` |

#### 6. 验收摘要

- `cargo test`：**39 项全部通过**。
- 联网内容实测：搜索「雪」返回 20 条结果；下载「雪的梦幻 Snow dreams」生成 `[15025]` 文件并加入当前播放列表、自动载入；含 ID 匹配与标题匹配的曲目显示「✓ 已下载」。
- 试听模式实测：加载 19 秒示例曲目后开启试听并播放，按钮保持黑色高亮、状态栏显示「正在通过内置 MIDI 播放器试听所选 MIDI（不向游戏发送按键）」、进度按倍速/时间正常推进；停止和关闭试听模式后恢复正常按键模式。
- 完整构建信息、Release 文件大小/SHA-256 与未验证项见 [`docs/verification.md`](docs/verification.md)。

### 2027-01-02：删除图标统一为垃圾桶

- 全项目盘点并替换了所有旧的「方框 ✕」删除图标：播放列表顶部的 **删除** 按钮，以及每个曲目行末尾的移除按钮。两处现在都使用 GPUI Kit 完整图标目录中的 `gpui_kit::assets::IconName::Trash`（Lucide 垃圾桶图标）。
- 原来的组件默认图标集合不包含 `Trash`，因此 `main.rs` 的资产源从 `gpui_kit::assets::Assets` 切换为 `gpui_kit::assets::AllAssets`（内嵌完整 Lucide 图标目录）。`round_button` 辅助函数改为接受 `impl Into<Icon>`，从而兼容默认图标与完整目录图标；按钮尺寸、颜色、点击逻辑、tooltip/无障碍标签均保持不变。
- 去重检查确认项目里已无 `IconName::Delete` 使用；对话框的关闭 `✕`、在线结果操作等其它图标保持不变。

![删除操作统一为垃圾桶图标](docs/preview-trash-icons.png)

### 2027-01-02：点击下载先选择目标播放列表（Picker 菜单）

- 「联网内容」中尚未下载的搜索结果的 **下载** 按钮改为打开 GPUI Kit `DropdownMenu` + `PopupMenu` 下拉 Picker，不再直接加入当前列表。菜单位于按钮下方、右边缘对齐，标题为「下载到播放列表」，分隔线下列出**软件中当前的全部播放列表**；每项显示 `列表名 · N 首`，与当前激活列表一致的那一项带 ✓ 选中标记。
- 选择任意菜单项后，才开始后台下载并保存到该目标列表。目标列表的索引与名称会随下载任务一起保存；完成时如果索引失效会按列表名重新查找，若目标列表已被删除则提示错误并告知文件保存位置。
- **选择当前播放列表**：沿用原流程，下载完成后加入当前列表、载入到播放器并写入 `LastFile`，Toast 显示「已下载并加入当前播放列表：曲名」。
- **选择其它播放列表**：只把下载文件加入目标列表并保存配置，Toast 显示「已下载到播放列表「列表名」：曲名」；当前列表、已载入曲目与 `LastFile` 保持不变，不会悄悄切换列表。
- 下载完成后「已下载」判定仍覆盖全部播放列表，因此无论下载到哪个列表，该搜索结果都会显示绿色 **✓ 已下载**。下载期间按钮仍禁用，防止重复请求；菜单的打开/关闭、键盘导航和点击外部关闭由 GPUI Kit 的 Popup 组件负责。

### 2027-01-02：修复同名但不同曲目被误标「已下载」

- **问题原因**：旧匹配逻辑在 ID 后缀不匹配时会去掉文件的 ` [数字]` 编号，再拿歌名去比较。于是文件 `我的世界 [131478].mid` 会让另一个同名但不同 MidiShow 曲目（例如 `我的世界 [159745]`）也被标成「✓ 已下载」。
- **修复规则**：先比较文件名末尾的精确 MidiShow ID；**只要文件名带有 ` [数字]` 后缀且编号与当前结果不同，就直接视为另一首曲目，不再回退到标题比较**。只有文件名没有数字编号的手动导入文件，才继续用去掉扩展名、标点与大小写差异后的标题做回退匹配。
- 新增回归测试 `downloaded_match_never_falls_back_to_title_for_different_ids`，覆盖「同名不同 ID 不匹配」「相同 ID 匹配」「无编号手动文件按标题回退」三种情况；测试总数 **39 项，全部通过**。

![修复后：同名但不同 ID 的曲目不再互相误标](docs/preview-online-match-fixed.png)

### 2027-01-02：点击「✓ 已下载」跳转到播放列表并选中曲目

- 「✓ 已下载」Button 已从不可点击改为可点击，并加上 tooltip「点击跳到所在播放列表并选中这首曲目」。点击后：
  1. 当前页从「联网内容」切回「当前内容」；
  2. 根据匹配结果找到曲目所在的播放列表，切换到该列表并清空本地曲目搜索框；
  3. 选中并载入对应曲目（同单击曲目行，只载入、**不自动播放**）；
  4. 把曲目列表滚动到该曲目，确保高亮行在可视区域中。
- 位置解析不再只返回「是否已下载」：`online::playlist_file_matches(stem, item)` 供 UI 的已下载判定与 `AppView::find_online_item_location` 共用，返回 `(播放列表索引, 曲目索引)`。沿用精确 MidiShow ID 优先、带编号文件绝不按标题回退、只有无编号手动文件才标题匹配的规则。
- 为播放列表增加 `ScrollHandle`（`track_scroll` / `.track_scroll(&self.track_scroll)`），跳转时调用 `scroll_to_item(track_index)`。由于跳转前清空了搜索框，列表恢复为完整顺序，索引与原始曲目序号一致。
- 调试版真实窗口验证：临时测试配置从 `CurrentIndex=0`（洛克王国主题音乐）开始，搜索「我的世界」后点击第 08 行 `我的世界 [131478]` 的「✓ 已下载」；界面切回「当前内容」并切换到该曲目所在列表「我的世界 · 5 首」，最后一行 `我的世界 [131478]` 高亮并显示「已载入」；配置文件 `CurrentIndex` 由 0 变为 1、`LastFile` 变为该文件。过程未自动开始播放。39 项单元测试通过。

![点击已下载跳转并选中对应曲目](docs/preview-jump-downloaded.png)

### 2027-01-02：通道数量改为随曲目轨道动态变化

- 通道不再固定为 8 个，也不再随固定数组渲染。加载含 **N 个可播放（非空）音轨** 的 MIDI 时，通道数为 **N + 1**：`通道1` 固定为「全部音轨」通道，`通道2…N+1` 按 MIDI 真实音轨顺序依次绑定到每条非空音轨（音轨下拉显示真实的 `04 · ...` 等编号）；未载入曲目时只显示 1 个全部音轨通道。
- 新增 `playable_track_indices()`（筛掉 `note_count == 0` 的空音轨）、`visible_channel_count()`、`active_channels()` 与 `sync_channels_for_midi()`：每次加载另一首曲目时，通道 0 设 `track=None`，其余通道设到对应的非空音轨索引；重复载入同一首不重置。**只有当前 N+1 个可见通道送入 Engine**，窗口/移调/启用状态仍按通道槽位保存。
- 通道配置数组只增不减：曲目变短时多余通道仅隐藏、不参与本次播放，切回较长曲目时复用原先的窗口/移调等设置；需要新槽位时默认停用并继承通道 1 的目标窗口。配置文件原先固定 8 个 `[Channel_N]` 的限制已取消：解析时会读取文件中任意数量的 Channel 段（上限保护 4096），保存时也不再 `.take(8)`；`sanitize` 只保证至少有 1 个通道。对应新增配置测试 `config_roundtrips_more_than_eight_dynamic_channels`。
- 动态通道新增时通过 `ensure_channel_controls(window, cx)` 补齐该通道的 `Combobox`（窗口/音轨）、移调 `NumberInput` 及事件订阅，`poll_runtime` 每轮先补齐控件再同步选项。展开区最高 `168px` 并启用 `overflow_y_scroll`，通道超过 8 个（4 行）时可在区域内纵向滚动，避免挤掉下方功能。
- 调试版真实窗口验证：载入 `星河练习曲.mid`（5 条 MIDI 轨道，其中第 1 条为空轨、4 条可播放）展开后显示 5 个通道：通道 1 全部音轨，通道 2–5 分别绑定真实音轨 02–05；载入 `DNF 迷妄之塔 Illusiontower (Full Version) [75166].mid`（14 条 MIDI 轨道、10 条可播放）显示 11 个通道，通道 2 起映射真实音轨 04、05、…、14；配置文件自动扩展为 `[Channel_0]`…`[Channel_10]`，track 为 `-1` + `3,4,5,6,7,8,9,10,12,13`。展开视图截图见下。
- **39 项单元测试全部通过**。

![动态通道：5 条总轨中 4 条可播放，因此显示 5 个通道](docs/preview-dynamic-channels.png)

![14 条总轨中 10 条可播放，展开区显示 11 个通道并可在区域内滚动](docs/preview-dynamic-channels-long.png)

### 2027-01-02：空音轨保留在音轨下拉中并置灰

- 音轨下拉不再过滤 `note_count == 0` 的空音轨，而是按 MIDI 原始轨道顺序列出 **全部音轨**；空音轨仍然显示真实的 `01 · 音轨 1（0 音符）` 等编号与名称，但整行文字为浅灰色且不可选择。
- 新增 GPUI Kit Combobox 项类型 `TrackComboItem`（`SearchableListItem<Value = Option<usize>>`）：`None` 表示「全部音轨」，`Some(index)` 表示真实 MIDI 音轨索引；`empty` 为真时 `disabled()` 返回 `true` 且 `render()` 使用 `FAINT` 灰色。所有音轨下拉实体类型改为 `SearchableVec<TrackComboItem>`，Change 事件直接读取 `Option<usize>` 值，不再通过标签字符串反查轨道。
- 空音轨只用于下拉展示，**不占通道、不参与自动通道映射**：通道数量与「全部音轨 + 每条非空音轨」的绑定仍使用 `playable_track_indices()`。点击空音轨选项不会改变通道的 Track 值（实测点击灰色的 `01 · 音轨 1（0 音符）` 后配置仍为 `Track=-1`，菜单保持打开、选中的「全部音轨」✓ 未变）。
- 调试版真实窗口验证：载入 14 条 MIDI 轨道的曲目后，音轨下拉显示灰色 `01 · 音轨 1（0 音符）`、`02 · 音轨 2（0 音符）`、`03 · Hypersonic 2（0 音符）`，随后 `04 · This Midi By Silgm（516 音符）` 等正常深色可选；截图见下。39 项单元测试通过。

![空音轨保留下拉中并显示为灰色不可选](docs/preview-empty-tracks-gray.png)

### 2027-01-02：曲目行播放/暂停图标同步 · 删除最后一个列表重置为「默认列表」

- **曲目行末尾按钮随播放状态切换**：`render_track_row` 根据 `is_loaded && status == Playing` 选择 `IconName::Pause` 或 `IconName::Play`，并设置对应 tooltip（暂停 / 播放）。正在播放的行显示暂停图标；点击该行按钮时 `play_track_row` 检测到当前正在播放的正是这首曲目，会调用 `engine.pause()` 并刷新快照，图标恢复为播放；再次点击从暂停位置继续。点击其它行的播放按钮仍会载入并播放对应曲目，主导航栏与 F12 的播放/暂停行为保持原样。
- **删除最后一个播放列表时的重置逻辑**：当 `config.playlists.len() <= 1`，确认对话框改为提示「这是最后一个播放列表。确认后将清空其中的曲目并重置名称为『默认列表』；磁盘上的 MIDI 文件不会被删除。」，确认按钮为「删除并重置」。确认后不再弹出「至少需要保留一个播放列表」的拒绝提示，而是清空该列表的曲目、把名称设为「默认列表」、保持 `current_playlist = 0`，清空搜索框并调用 `unload_current`（停止播放、清空已载入曲目和 `LastFile`、同步动态通道），保存配置并提示「播放列表已重置为『默认列表』」。
- 调试版真实窗口验证：加载示例曲目并点击播放后，曲目行右侧按钮由 ▶ 变为暂停图标；另一组测试配置仅有一个播放列表「默认列表 · 1 首」，点击顶部垃圾桶图标后弹出新的确认说明，点击「删除并重置」后界面显示「默认列表 · 0 首」和空列表占位，配置为 `Count=1`、`[Playlist_0] Name=默认列表`、`FileCount=0`、`CurrentIndex=0`，且 `LastFile` 已移除。39 项单元测试通过。

![播放时曲目行按钮切换为暂停](docs/preview-row-pause-icon.png)

![删除最后一个播放列表后重置为「默认列表」](docs/preview-last-playlist-reset.png)

### 2027-01-02：底部工具栏与速度/音域行上下位置对调

- `render_root` 的本地内容排列由「播放列表 → 播放控制 → 进度条 → 倍速/音域/延迟补偿行 → 通道区 → 底部工具栏」调整为「播放列表 → 播放控制 → 进度条 → 底部工具栏 → 倍速/音域/延迟补偿行 → 通道区」。
- 底部工具栏（加载键位、保存键位、重置键位、当前键位名、NTP、定时输入与按钮）现在位于原来的速度行上方；速度行（倍速、目标音域、延迟补偿、展开通道、当前文件名）位于其下方。「展开通道」后的通道折叠区仍紧贴速度行，展开时显示在速度行与状态栏之间。
- 仅调整布局顺序，未改动任何按钮/输入框的行为、尺寸、阴影、间距与状态逻辑；窗口高度不变。调试版真实窗口截图见下，39 项单元测试通过。

![工具栏与速度行位置已对调](docs/preview-tool-row-order.png)

### 2027-01-02：倍速改为按钮 + Picker 菜单，提供 2.0× 到 0.5× 的档位

- 倍速控件从播放控制行「试听模式」右侧的白底宽 `NumberInput` 改为与「随机播放」按钮同款的 GPUI Kit `Button`：使用默认白底样式、`shadow_xs`、`with_size(Size::Medium)`、左 `Gauge` 速度表图标（与倍速内容匹配，替换原来的 `ChevronsUpDown`），按钮文字为 `倍速 {当前值:.1}×`。
- 点击按钮用 `dropdown_menu_with_anchor(Anchor::TopLeft, ...)` 弹出 Picker 菜单：`label("播放倍速")`、分隔线、四个 `PopupMenuItem` 选项依次为 `2.0×`、`1.5×`、`1.0×`、`0.5×`，当前档 `checked(true)` 显示 ✓。点击选项调用新增的 `set_speed_preset(speed, cx)`：更新 `config.speed`、调用 `engine.set_speed(speed)`、`save_config_quiet` 保存 `Speed`，并 Toast「播放倍速 · 2.0×」；按钮文字随 `config.speed` 更新。
- 下方速度行仍从「目标音域」开始，后面是延迟补偿、展开通道与当前文件名；它不再含倍速输入框。旧的隐藏 `speed_input` / `speed_slider` 状态保留在 `AppView` 中但不再渲染，由新按钮取代交互入口。
- 调试版真实窗口验证：按钮左侧为 `Gauge` 速度表图标，按钮文字为「倍速 当前值×」；点击后菜单显示标题「播放倍速」、四项 2.0× / 1.5× / 1.0× / 0.5×，当前档带 ✓（截图记录为 2.0× 选中态）。选择其他档位后菜单关闭，按钮文字、Toast 与测试配置 `Speed` 同步更新。截图见下；39 项单元测试通过。

![倍速按钮与 Picker 菜单](docs/preview-speed-in-toolbar.png)

### 2027-01-02：倍速按钮前移到「下一曲」之后、播放模式按钮之前

- 在 `render_transport_row` 中，把「下一曲」后的临时空白 `div().w(px(2.))` 换成与其它工具栏一致的 `Self::render_toolbar_separator()`（1px × 19px，`BORDER` 颜色，左右 `mx_1`）。
- 整段 `speed-menu` 按钮（`Gauge` 图标、倍速文字与 Picker 菜单）从「试听模式」后面移到该分隔线之后、`mode-cycle`（播放模式）按钮之前。新的播放控制行顺序为：`上一曲 → 播放/暂停 → 停止 → 下一曲 → 竖分隔线 → 倍速 → 播放模式 → 单音模式/和弦分解 → 试听模式 → 弹性留白 → F12 状态`。
- 倍速按钮的样式、`Gauge` 图标、Picker 菜单四档（2.0× / 1.5× / 1.0× / 0.5×）、`set_speed_preset` 的逻辑均未改动。调试版真实窗口验证：分隔线可见，`倍速 1.0×` 按钮位于其右侧、`单曲循环` 按钮左侧；截图见下。39 项单元测试通过。

![倍速按钮位于分隔线后、播放模式按钮前](docs/preview-speed-position.png)

### 2027-01-02：目标音域/延迟补偿移至底部工具栏，NTP 与定时行下移

- 将「目标音域 最小↔最大」组、其后的竖分隔线与「延迟补偿」组从 `render_speed_pitch_row` 整体移入 `render_bottom_row`，紧接在 `加载键位 / 保存键位 / 重置键位` 和当前键位名之后，即红圈所指位置。目标音域与延迟补偿的标签、NumberInput 尺寸（100/108px）、浅灰样式、范围与原有回调全部不变。
- 1080px 宽度下把两组控件同时塞入底部工具栏后，右侧 NTP/定时会被挤出窗口（实测被裁切），因此把 **NTP 状态胶囊、竖分隔线、「定时」标签、定时输入框、定时按钮** 整组移到下一行左侧（原目标音域/延迟补偿所在行）；同行的右侧仍是竖分隔线、「展开通道 / 收起通道」按钮与文件图标/文件名。NTP 时钟状态计算（`NtpClock::global()`、`ntp_text`、`toggle_schedule`）一并移入 `render_speed_pitch_row`。
- 调整后的两行：① `加载键位 / 保存键位 / 重置键位` + 当前键位名 + `目标音域` + `延迟补偿`；② `NTP 状态` + `定时输入 / 定时按钮` + 弹性留白 + `展开通道` + 当前文件名。通道折叠区仍紧接在第二行下方。已移除底部行多余的 `div().flex_1()`；`render_bottom_row` 的 window 参数改名为 `_window`。
- 调试版真实窗口（1080×660 与最小 1000×600）验证：目标音域、延迟补偿、NTP、定时输入与定时按钮全部完整显示，无截断；截图见下。39 项单元测试通过。

![目标音域和延迟补偿已移到键位名之后，NTP/定时下移一行](docs/preview-pitch-latency-moved.png)

### 2027-01-02：目标音域改用 GPUI Kit Slider 的 Range 模式

- 移除目标音域的最小/最大两个 `NumberInput` 及中间的 `↔` 文本；改为 `SliderState` + `Slider` 的 Range 双滑块：`SliderState::new().min(0.0).max(127.0).step(1.0).default_value((config.pitch_min as f32, config.pitch_max as f32))`，在底部工具栏的「目标音域」标签后以 `168px` 宽度显示，右侧用 Consolas `11.5px` 实时显示 `最小 ↔ 最大`（如 `48 ↔ 83`）。
- 新增 `AppView.pitch_range_slider: Entity<SliderState>`，并删除旧的 `pitch_min_input` / `pitch_max_input` 字段、初始化与 InputEvent 订阅；Range Slider 的 `SliderEvent::Change | Release` 将 `SliderValue::Range(start, end)` 四舍五入为 `u8` 并限制在 0–127 内，更新 `config.pitch_min/max`、调用 `engine.set_options(config.options())`、保存配置并刷新只读数值。`SliderValue` 自身保证 start ≤ end，额外做一次 min/max 交换防护。
- 切换键位预设时调用新的 `sync_pitch_slider(window, cx)`（原 `sync_pitch_inputs`）把预设音域写回 Range Slider 的两个滑块。范围仍为 `0–127`、步进 `1`，只影响智能移调范围。
- 调试版真实窗口验证：默认 `48 ↔ 84`；点击轨道高端后最大值变为 `110`，读数变为 `48 ↔ 110`，测试配置 `PitchMin=48`、`PitchMax=110`，证明拖动/点击与配置同步正常。截图见下；39 项单元测试通过。

![目标音域 Range Slider](docs/preview-pitch-range-slider.png)

### 2027-01-02：底部功能区改为 GPUI Kit GroupBox 左中右三块

- 将原来的两行工具控件合并为一行三个并排的 GPUI Kit `GroupBox`（默认 Normal 变体加自定义白底 `SURFACE`、1px `BORDER_SOFT` 边框、8px 圆角、`shadow_xs`、`pt_1 px_2 pb_2` 紧凑内边距、`gap_1`），每块都有 10.5px 半粗体灰标题：
  - 左「键位」：第一行 `加载键位` / `保存键位` / `重置键位`（按钮间距改为 `gap_1`），第二行显示当前键位名。
  - 中「音域 · 延迟 · 定时」：第一行目标音域双滑块 Range Slider（宽度从 168 调为 150px 以适配三栏）、`48 ↔ 84` 读数、竖分隔线、延迟补偿 NumberInput；第二行 NTP 状态胶囊、竖分隔线、`定时` 标签、定时输入框与 `定时/取消定时` 按钮。
  - 右「通道与信息」：第一行 `展开通道 / 收起通道` 按钮，第二行文件图标 + 当前文件名（省略号截断）。右侧栏宽 200px、左侧栏宽 292px，中间栏弹性占用剩余宽度。
- 新函数 `render_control_groups` 取代原 `render_bottom_row` / `render_speed_pitch_row` 两个行函数，`render_root` 只保留一次调用；`render_channels_collapsible` 仍紧随三块下方。所有按钮、Range Slider、NTP/定时输入与通道展开逻辑沿用原有代码，未改动行为。
- 调试版真实窗口验证：1080×660 下左中右标题与全部控件完整显示；最小 1000×600 下三栏也完整不溢出，截图见下。39 项单元测试通过。

![底部 GroupBox 左中右三块](docs/preview-control-groups.png)

### 2027-01-02：通道按钮移到播放控制行，文件信息移到状态栏

- 把 `channels-toggle` 按钮（展开/收起通道）从右侧「通道与信息」GroupBox 移到 `render_transport_row` 的 `试听模式` 按钮之后、弹性留白/F12 状态之前，即红圈位置。按钮样式、Chevron 图标与 `channels_expanded` 切换逻辑不变；展开后按钮文案从「展开通道」变为「收起通道」，通道条继续显示在两个 GroupBox 下方。
- 把 `current_file` 的 `FileText` 图标与文件名从右侧 GroupBox 移到底部状态栏右侧、BPM 之前（绿圈位置）。信息槽宽 170px，`justify_end()` 使文本靠近 BPM，`min_w_0`/`overflow_hidden`/`truncate` 保留省略号截断；无已载入文件时仍显示「未选择文件」。
- 右侧 GroupBox 的内容已全部移出，因此删除 `info_group` 及外层右栏，底部保留左「键位」与右侧自适应宽度的「音域 · 延迟 · 定时」两个 GroupBox。
- 调试版真实窗口验证：播放控制行中 `试听模式` 右侧显示 `展开通道`，点击后切换为 `收起通道` 并显示通道条；状态栏右侧 `FileText 星河练习曲` 紧邻 `BPM: 96 | 4/4` 左侧。39 项单元测试通过。截图见下（展开态）。

![通道按钮位于试听模式右侧、文件信息位于状态栏 BPM 前](docs/preview-toggle-status-expanded.png)

### 2027-01-02：底部改为参考图的单行圆角工具栏

- 将两个并排 GroupBox 改为**一个无标题的横向 GPUI Kit `GroupBox`**：白底 `SURFACE`、1px `BORDER_SOFT` 边框、8px 圆角、`shadow_xs`、`p_2` 内边距；内部只有一条 `h_flex` 行，按参考图用 `render_toolbar_separator()` 竖线分成四段：
  - 左段：`加载键位` / `保存键位` / `重置键位` 三个按钮；当前键位名从单独一行移入「加载键位」的 tooltip。
  - 音域段：`音域` 标签 → 数值读数（如 `48 ↔ 84`）→ 宽 120px 的 Range Slider（双滑块）。
  - 延迟补偿段：原来的 11px 标签 + NumberInput + `ms`，保持浅灰无边框外观。
  - 定时段：NTP 胶囊、`定时` 标签、100px 定时输入框、`定时 / 取消定时` 按钮全部排在同一行。
- 移除了 GroupBox 的标题、左右栏容器及两行布局。下方状态栏保持原样（左侧状态提示，右侧文件信息 + BPM + 权限入口）；通道展开按钮仍在播放控制行的「试听模式」右侧。
- 调试版真实窗口验证：1000×740 与 1080×660 下单行工具栏全部控件完整显示、不溢出；截图见下。39 项单元测试通过。

![底部单行圆角工具栏](docs/preview-bottom-dock.png)

### 2027-01-02：音域区改为只读显示

- 从底部单行工具栏的音域段移除 `Slider`（120px Range 双滑块），只保留 11px「音域」标签与 11.5px Consolas 的当前范围读数（例如 `音域 48 ↔ 84`）。读数后面直接是竖分隔线与延迟补偿段。
- 删除 `AppView.pitch_range_slider` 字段与 `SliderState` 创建代码、`SliderEvent` 订阅、`sync_pitch_slider` 同步方法，以及切换键位预设时的同步调用；音域不再有任何界面设置入口。
- 音域仍由 `config.pitch_min/pitch_max` 驱动显示，加载键位预设时自动设为对应范围（FF14 `48–84`、燕云十六声 `48–83`），`engine.set_options(config.options())` 继续按该范围做智能移调；配置文件中的 `PitchMin` / `PitchMax` 字段保留。
- 调试版真实窗口验证：工具栏显示 `音域 48 ↔ 84 | 延迟补偿 …`，滑块不再出现；39 项单元测试通过。截图见下。

![音域只显示当前范围，没有滑块](docs/preview-pitch-display-only.png)

### 2027-01-02：单音模式 / 和弦分解按钮加上图标

- 在 `decompose_button` 的 `.label(...)` 前增加 `.icon(...)`：`config.decompose == true` 时使用共享 Lucide 图标 `gpui_kit::assets::IconName::Music`（双音符，对应和弦分解），否则使用 `gpui_kit::assets::IconName::Music2`（单个带符尾音符，对应单音模式）。
- 图标位于按钮文字左侧，随模式切换同步变化；按钮的选中 Primary 黑色样式、点击切换、`toggle_decompose` 与 `config.decompose` 保存逻辑不变。
- 调试版真实窗口验证：默认单音模式显示单音符图标 +「单音模式」；`Decompose=1` 时显示双音符 +「和弦分解」。39 项单元测试通过。

![单音模式按钮带单音符图标](docs/preview-mode-single.png)

![和弦分解按钮带双音符图标](docs/preview-mode-chord.png)

### 2027-01-02：定时与 NTP 顺序互换，最右端 Toggle 加状态文字

- 底部单行工具栏中，延迟补偿后的顺序改成 **`定时` 标签 → 定时输入框 → `定时 / 取消定时` 按钮 → NTP 状态胶囊**（NTP 原先在前）。
- 最右端的 GPUI Kit 按钮式 Toggle 仍通过 `div().flex_1()` 始终靠右；新增随状态变化的文字：未展开显示「打开通道」+ `ChevronDown`，展开后显示「收起通道」+ `ChevronUp`。`Toggle::…checked(self.channels_expanded).label(...).icon(...).on_click(...)`，点击仍切换 `channels_expanded` 并驱动 `Collapsible`。
- 为在 1000px 宽度下容纳 Toggle 的状态文字且不挤压定时输入框，底部工具栏行间距从 `gap_2` 调为 `gap_1`。
- 调试版真实窗口验证：1080×660 与 1000×740 下 NTP 在定时控件右侧，Toggle 仍贴最右；点击后文字从「打开通道」变「收起通道」且通道条展开。39 项单元测试通过。
+
![底部最右端 Toggle 显示打开通道](docs/preview-channel-toggle.png)
+
![点击后显示收起通道并展开](docs/preview-channel-toggle-on.png)
+
### 2027-01-02：通道 Toggle 文字前增加滑块图标

- 在底部最右端 `channels-toggle` 的 `Toggle` 中，于 `.label(...)` 之前加入 `.icon(gpui_kit::assets::IconName::SlidersHorizontal)`。现在按钮从左到右为：滑块图标 → 状态文字（未展开「打开通道」/ 展开「收起通道」）→ `ChevronDown/ChevronUp` 箭头。
- 图标与文字之间在标签字符串前保留一个空格以留出间距；Toggle 的浅灰圆角按钮态、`checked(self.channels_expanded)`、`on_click` 状态切换与 `div().flex_1()` 最右对齐均保持不变。
- 调试版真实窗口验证：1000×740 下按钮仍完整位于底栏最右端；点击后文字从「打开通道」切换到「收起通道」且通道条展开。39 项单元测试通过。

![通道 Toggle 文字前的滑块图标](docs/preview-channel-toggle.png)

![展开后显示收起通道](docs/preview-channel-toggle-on.png)

### 2027-01-02：新增 WebAssembly（Web）界面预览

- 抽出库入口 [`src/lib.rs`](src/lib.rs)，新增 [`src/web.rs`](src/web.rs)：使用 GPUI Kit `WebPlatform` 的单线程 WASM 路径，以 `wasm-bindgen` 的 `run()` 启动共享 `AppView`；加载内嵌的 Inter、JetBrains Mono、Noto Sans SC 与 IBM Plex Sans 字体，并应用与桌面版相同的主题。`Cargo.toml` 增加 `cdylib`/`rlib` 库目标和 `wasm32` 依赖，桌面专属依赖与 `windows_subsystem` 按目标平台门控；`build.rs` 只在 Windows 目标写入图标资源。
- 为不可用能力增加 `*_web.rs` 安全占位与 `#[cfg(target_family = "wasm")]` 分支：Windows 窗口枚举 / 按键注入、全局 F12、MIDI 合成器试听、NTP 与在线搜索 / 下载不执行；本地 MIDI / 键位文件对话框和导入、导出给出明确的「Web 版暂不支持…」提示。Web 端状态显示「F12 不可用」，不伪报占用。后台播放线程未启动，界面暂时只做预览。
- 新增 `scripts/build-web.ps1`：以 `wasm32-unknown-unknown`（8 MB 栈）构建、调用 `wasm-bindgen 0.2.132` 生成 ES 模块，并组装 `dist/web/`；应用使用的 SVG 图标通过 `gpui_kit_assets::icon_assets!` 编译期内嵌，不依赖运行时图标请求或 CDN。新增 `web/index.html`、`web/main.js`、OFL 字体与 `web/README.md` 说明。
- 验证：Edge 159（headless、SwiftShader WebGL2）在 1622×1036 视口下加载成功，无 WASM panic；点击底部 Toggle 后按钮变为「收起通道」并显示「通道1」，点击「导入文件」后底部提示「Web 版暂不支持导入本地 MIDI 文件」。Windows `cargo test` 仍为 39 项通过。注意 Python 3.12 自带 `http.server` 需加 `--protocol HTTP/1.1`，推荐命令见上文「Web 版」。

![WebAssembly 版初始界面](docs/preview-web.png)

![WebAssembly 版通道展开](docs/preview-web-channels.png)

![WebAssembly 版不支持本地导入提示](docs/preview-web-unsupported.png)

### 2027-01-02：Web 版正文字重调粗

- 把 Web 版原来只有 100 字重的 `Noto Sans SC Thin` 换成 Noto Sans SC 的 Regular / Medium / SemiBold / Bold 四个静态字重（400 / 500 / 600 / 700），并由 `src/web.rs` 随 WASM 内嵌。`src/theme.rs` 的 Web 字体族改为 `Noto Sans SC`，GPUI 的字体权重匹配现在会为普通正文、控件标签和弹层标题分别选择真实字面，而不是让所有文字都回退到 Thin。字形覆盖界面文本与常用简体字集；最终 WASM 为 22.07 MB。
- 重新在 Edge 159 headless WebGL2 下验证 1622×1036 与 1000×740 两个视口：布局完整、无 Noto 字体加载/匹配警告，通道展开与「暂不支持导入本地 MIDI 文件」提示正常。相同分辨率下 1622×1036 截图的深色像素由 9266 增至 13610（约 +47%），正文明显更清晰。`docs/preview-web*.png` 与 `web/README.md` 已同步更新；Windows `cargo test` 仍为 39 项通过。

### 2027-01-02：Web 版支持本地 MIDI 导入与真实播放进度

- **导入**：`src/web.rs` 增加 `enqueueMidiImport(name, bytes)`，`web/main.js` 新增 `__goMidiChooseMidiFiles()` 和一个 `multiple` 的浏览器文件输入框（接受 `.mid` / `.midi`）。`AppView::import_midi_files` 点击后打开系统文件选择器，JS 读取 `File.arrayBuffer()` 并放入 WASM 队列；33 ms 的 UI 轮询用 `MidiFile::from_bytes` 解析到 `midi_cache`，再以虚拟路径 `Web MIDI/<文件名>` 加入播放列表。非 MIDI 文件、超限/失败解析会 toast 提示，不再显示「暂不支持导入本地 MIDI 文件」。
- **播放**：新增 `Engine::web_tick`，由 `poll_runtime` 每 33 ms 驱动单线程 WASM 状态机，真实推进 `current_time`、进度条、倍速、AB 循环、点击跳转和自然结束（会触发原 `completion_seq` 的播放完成 / 单曲循环 / 列表续播逻辑）。`AppView::track_available` 让 Web 上缓存中的曲目可被上一曲 / 下一曲 / 初始播放识别；`ConfigStore::save` 在 wasm 上 no-op，导入后不再出现「保存配置失败」toast。普通模式仍不会向任何游戏窗口发送按键。
- **试听**：Web 版「试听模式」改为浏览器 WebAudio 振荡器合成（note on/off、力度包络、音频上下文只允许在用户手势后解锁）；音频上下文在 `main.js` 的页面 pointerdown / keydown 时恢复，断点 seek 与停止会静音所有声部。Windows 版仍使用原来的 Windows MIDI 合成器。
- **验证**（Edge 159 headless SwiftShader WebGL2，1622×1036 与 1000×740）：通过真实浏览器文件选择器载入 `dist/samples/星河练习曲.mid`，曲目行显示 `00:19 · 184 音符 · 5 音轨`；点击播放约 2.6 秒后时间到 `00:03`，暂停后 1.2 秒截图完全一致；点击进度条约 50% 处跳到 `00:10`，点击尾端后到 `00:19` 并 toast「播放完成」。开启试听后 1.8 秒内统计到 53 次 WebAudio note on/off 事件，控制台无 JS/WASM 错误。WASM 为 22.37 MB，Windows `cargo test` 仍为 39 passed。

![Web 版导入本地 MIDI 曲目](docs/preview-web-import.png)

![Web 版播放中：进度推进](docs/preview-web-playing.png)

![Web 版 WebAudio 试听模式](docs/preview-web-audition.png)

### 2027-01-02：Web 版实现 MidiShow 在线搜索与下载

- 去掉 `online::search` / `online::download` 的 wasm 占位：`src/app/online.rs` 新增异步 `web_search` / `web_download`，使用浏览器 `fetch` 访问同一个社区中转 API（`/api/search`、`/api/fetch` 与返回的 MIDI 文件 URL；该服务的 CORS 允许当前页面来源）。搜索仍由原 `online_request_seq` 防止旧请求覆盖新结果。
- 下载路径由 `cx.spawn` 异步等待：校验 `MThd` 头、用 `MidiFile::from_bytes` 解析后写入页面内存 `midi_cache`，虚拟路径为 `Web MIDI/<清洗后的曲名> [<id>].mid`，加入所选播放列表；当前列表会立即载入，其它列表只加入并向 toast 确认。原「已下载」匹配、跳转当前内容载入、Tag 编号与播放逻辑继续复用。`Cargo.toml` 为 wasm 目标增加 `wasm-bindgen-futures`、`js-sys` 与 `web-sys` 的 Request/Response/RequestInit 等特性。
- **验证**（Edge 159 headless，1622×1036）：点击「联网内容」输入 `星` 并回车，显示 20 条结果（首条 `星之所在`）；点击首行「下载」→「默认列表」，约 3 秒后该行变为绿色「✓ 已下载」，底栏显示 `星之所在 [15301] BPM:80 | 4/4`；点击「已下载」跳回当前内容，显示 `星之所在 15301 · 02:59 · 888 音符 · 3 音轨`，点击播放 1.8 秒后进度到 `00:02`。控制台无 JS/WASM 错误。WASM 22.43 MB，Windows `cargo test` 39 passed。

![Web 版 MidiShow 搜索结果](docs/preview-web-online-search.png)

![Web 版在线下载后显示已下载与当前曲目信息](docs/preview-web-online-download.png)

![Web 版下载到当前播放列表并开始播放](docs/preview-web-online-loaded.png)

### 2027-01-02：顶部新增「AI相关内容」Tab

- 在共享 `AppTab` / `TabBar` 中新增第三个标签「AI相关内容」，位于「联网内容」右侧；选中索引、点击分发、顶部右侧说明与状态栏都补齐第三个分支。桌面版与 Web 版共用同一渲染代码，因此两边同时生效。
- 新增 AI 内容占位页：顶部为「AI相关内容」标题与「敬请期待」标记，主体为带 `Bot` 图标的留白卡片和「这里将展示与 AI 相关的功能与内容。」说明，便于后续接入具体 AI 功能。
- 验证：Web 版在 Edge 159 headless WebGL2、1622×1036 与 1000×740 视口下确认 Tab 位置在「联网内容」之后，点击可切换到占位页并正常切回「当前内容」「联网内容」；桌面 Release 已重建为 20,583,936 字节并完成启动/关闭冒烟验证，Windows `cargo test` 仍为 39 passed。

![顶部新增「AI相关内容」Tab](docs/preview-web-ai-tab.png)

## 测试与验证

```text
cargo test  →  39 passed; 0 failed
```

覆盖内容：Format 0/1 与变速/SMPTE、running status、错误文件边界、键位文本/编码/修饰键、两套内置键位、智能移调、冲突消解、和弦分解、配置 Unicode 往返、SNTP 数据包解析/聚合、引擎加载/暂停/继续/跳转/AB/配置热更新/定时、播放列表导航、定时时间解析。

界面另外通过真实运行（示例曲目）验证：启动加载、播放/暂停/进度、右键 AB 循环与箭头标记、键位选择「燕云十六声」、窗口、播放列表与音轨 Combobox 下拉与统一圆角布局。为安全验证，运行验证时使用 `GO_MIDI_DISABLE_INPUT=1`，不会向系统注入按键。

详细工具链版本、Release 文件大小与 SHA-256、未验证项见 [`docs/verification.md`](docs/verification.md)。

## 许可证

MIT。原项目版权：Copyright (c) 2026 qr-rp；见 [LICENSE](LICENSE)。本项目保留同一 MIT 许可证，并注明基于 GO_Midi 重构。

---

原项目保持原样：[qr-rp/GO_Midi](https://github.com/qr-rp/GO_Midi)。本仓库仅包含 Rust 重构版源码、文档和示例资源。
