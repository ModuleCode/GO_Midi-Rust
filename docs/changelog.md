# 更新记录

> 详细迭代历史。项目入口见 [README](../README.md)。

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

![播放列表：歌名后的编号 Tag](preview-number-tag.png)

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
- 完整构建信息、Release 文件大小/SHA-256 与未验证项见 [`docs/verification.md`](verification.md)。

### 2027-01-02：删除图标统一为垃圾桶

- 全项目盘点并替换了所有旧的「方框 ✕」删除图标：播放列表顶部的 **删除** 按钮，以及每个曲目行末尾的移除按钮。两处现在都使用 GPUI Kit 完整图标目录中的 `gpui_kit::assets::IconName::Trash`（Lucide 垃圾桶图标）。
- 原来的组件默认图标集合不包含 `Trash`，因此 `main.rs` 的资产源从 `gpui_kit::assets::Assets` 切换为 `gpui_kit::assets::AllAssets`（内嵌完整 Lucide 图标目录）。`round_button` 辅助函数改为接受 `impl Into<Icon>`，从而兼容默认图标与完整目录图标；按钮尺寸、颜色、点击逻辑、tooltip/无障碍标签均保持不变。
- 去重检查确认项目里已无 `IconName::Delete` 使用；对话框的关闭 `✕`、在线结果操作等其它图标保持不变。

![删除操作统一为垃圾桶图标](preview-trash-icons.png)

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

![修复后：同名但不同 ID 的曲目不再互相误标](preview-online-match-fixed.png)

### 2027-01-02：点击「✓ 已下载」跳转到播放列表并选中曲目

- 「✓ 已下载」Button 已从不可点击改为可点击，并加上 tooltip「点击跳到所在播放列表并选中这首曲目」。点击后：
  1. 当前页从「联网内容」切回「当前内容」；
  2. 根据匹配结果找到曲目所在的播放列表，切换到该列表并清空本地曲目搜索框；
  3. 选中并载入对应曲目（同单击曲目行，只载入、**不自动播放**）；
  4. 把曲目列表滚动到该曲目，确保高亮行在可视区域中。
- 位置解析不再只返回「是否已下载」：`online::playlist_file_matches(stem, item)` 供 UI 的已下载判定与 `AppView::find_online_item_location` 共用，返回 `(播放列表索引, 曲目索引)`。沿用精确 MidiShow ID 优先、带编号文件绝不按标题回退、只有无编号手动文件才标题匹配的规则。
- 为播放列表增加 `ScrollHandle`（`track_scroll` / `.track_scroll(&self.track_scroll)`），跳转时调用 `scroll_to_item(track_index)`。由于跳转前清空了搜索框，列表恢复为完整顺序，索引与原始曲目序号一致。
- 调试版真实窗口验证：临时测试配置从 `CurrentIndex=0`（洛克王国主题音乐）开始，搜索「我的世界」后点击第 08 行 `我的世界 [131478]` 的「✓ 已下载」；界面切回「当前内容」并切换到该曲目所在列表「我的世界 · 5 首」，最后一行 `我的世界 [131478]` 高亮并显示「已载入」；配置文件 `CurrentIndex` 由 0 变为 1、`LastFile` 变为该文件。过程未自动开始播放。39 项单元测试通过。

![点击已下载跳转并选中对应曲目](preview-jump-downloaded.png)

### 2027-01-02：通道数量改为随曲目轨道动态变化

- 通道不再固定为 8 个，也不再随固定数组渲染。加载含 **N 个可播放（非空）音轨** 的 MIDI 时，通道数为 **N + 1**：`通道1` 固定为「全部音轨」通道，`通道2…N+1` 按 MIDI 真实音轨顺序依次绑定到每条非空音轨（音轨下拉显示真实的 `04 · ...` 等编号）；未载入曲目时只显示 1 个全部音轨通道。
- 新增 `playable_track_indices()`（筛掉 `note_count == 0` 的空音轨）、`visible_channel_count()`、`active_channels()` 与 `sync_channels_for_midi()`：每次加载另一首曲目时，通道 0 设 `track=None`，其余通道设到对应的非空音轨索引；重复载入同一首不重置。**只有当前 N+1 个可见通道送入 Engine**，窗口/移调/启用状态仍按通道槽位保存。
- 通道配置数组只增不减：曲目变短时多余通道仅隐藏、不参与本次播放，切回较长曲目时复用原先的窗口/移调等设置；需要新槽位时默认停用并继承通道 1 的目标窗口。配置文件原先固定 8 个 `[Channel_N]` 的限制已取消：解析时会读取文件中任意数量的 Channel 段（上限保护 4096），保存时也不再 `.take(8)`；`sanitize` 只保证至少有 1 个通道。对应新增配置测试 `config_roundtrips_more_than_eight_dynamic_channels`。
- 动态通道新增时通过 `ensure_channel_controls(window, cx)` 补齐该通道的 `Combobox`（窗口/音轨）、移调 `NumberInput` 及事件订阅，`poll_runtime` 每轮先补齐控件再同步选项。展开区最高 `168px` 并启用 `overflow_y_scroll`，通道超过 8 个（4 行）时可在区域内纵向滚动，避免挤掉下方功能。
- 调试版真实窗口验证：载入 `星河练习曲.mid`（5 条 MIDI 轨道，其中第 1 条为空轨、4 条可播放）展开后显示 5 个通道：通道 1 全部音轨，通道 2–5 分别绑定真实音轨 02–05；载入 `DNF 迷妄之塔 Illusiontower (Full Version) [75166].mid`（14 条 MIDI 轨道、10 条可播放）显示 11 个通道，通道 2 起映射真实音轨 04、05、…、14；配置文件自动扩展为 `[Channel_0]`…`[Channel_10]`，track 为 `-1` + `3,4,5,6,7,8,9,10,12,13`。展开视图截图见下。
- **39 项单元测试全部通过**。

![动态通道：5 条总轨中 4 条可播放，因此显示 5 个通道](preview-dynamic-channels.png)

![14 条总轨中 10 条可播放，展开区显示 11 个通道并可在区域内滚动](preview-dynamic-channels-long.png)

### 2027-01-02：空音轨保留在音轨下拉中并置灰

- 音轨下拉不再过滤 `note_count == 0` 的空音轨，而是按 MIDI 原始轨道顺序列出 **全部音轨**；空音轨仍然显示真实的 `01 · 音轨 1（0 音符）` 等编号与名称，但整行文字为浅灰色且不可选择。
- 新增 GPUI Kit Combobox 项类型 `TrackComboItem`（`SearchableListItem<Value = Option<usize>>`）：`None` 表示「全部音轨」，`Some(index)` 表示真实 MIDI 音轨索引；`empty` 为真时 `disabled()` 返回 `true` 且 `render()` 使用 `FAINT` 灰色。所有音轨下拉实体类型改为 `SearchableVec<TrackComboItem>`，Change 事件直接读取 `Option<usize>` 值，不再通过标签字符串反查轨道。
- 空音轨只用于下拉展示，**不占通道、不参与自动通道映射**：通道数量与「全部音轨 + 每条非空音轨」的绑定仍使用 `playable_track_indices()`。点击空音轨选项不会改变通道的 Track 值（实测点击灰色的 `01 · 音轨 1（0 音符）` 后配置仍为 `Track=-1`，菜单保持打开、选中的「全部音轨」✓ 未变）。
- 调试版真实窗口验证：载入 14 条 MIDI 轨道的曲目后，音轨下拉显示灰色 `01 · 音轨 1（0 音符）`、`02 · 音轨 2（0 音符）`、`03 · Hypersonic 2（0 音符）`，随后 `04 · This Midi By Silgm（516 音符）` 等正常深色可选；截图见下。39 项单元测试通过。

![空音轨保留下拉中并显示为灰色不可选](preview-empty-tracks-gray.png)

### 2027-01-02：曲目行播放/暂停图标同步 · 删除最后一个列表重置为「默认列表」

- **曲目行末尾按钮随播放状态切换**：`render_track_row` 根据 `is_loaded && status == Playing` 选择 `IconName::Pause` 或 `IconName::Play`，并设置对应 tooltip（暂停 / 播放）。正在播放的行显示暂停图标；点击该行按钮时 `play_track_row` 检测到当前正在播放的正是这首曲目，会调用 `engine.pause()` 并刷新快照，图标恢复为播放；再次点击从暂停位置继续。点击其它行的播放按钮仍会载入并播放对应曲目，主导航栏与 F12 的播放/暂停行为保持原样。
- **删除最后一个播放列表时的重置逻辑**：当 `config.playlists.len() <= 1`，确认对话框改为提示「这是最后一个播放列表。确认后将清空其中的曲目并重置名称为『默认列表』；磁盘上的 MIDI 文件不会被删除。」，确认按钮为「删除并重置」。确认后不再弹出「至少需要保留一个播放列表」的拒绝提示，而是清空该列表的曲目、把名称设为「默认列表」、保持 `current_playlist = 0`，清空搜索框并调用 `unload_current`（停止播放、清空已载入曲目和 `LastFile`、同步动态通道），保存配置并提示「播放列表已重置为『默认列表』」。
- 调试版真实窗口验证：加载示例曲目并点击播放后，曲目行右侧按钮由 ▶ 变为暂停图标；另一组测试配置仅有一个播放列表「默认列表 · 1 首」，点击顶部垃圾桶图标后弹出新的确认说明，点击「删除并重置」后界面显示「默认列表 · 0 首」和空列表占位，配置为 `Count=1`、`[Playlist_0] Name=默认列表`、`FileCount=0`、`CurrentIndex=0`，且 `LastFile` 已移除。39 项单元测试通过。

![播放时曲目行按钮切换为暂停](preview-row-pause-icon.png)

![删除最后一个播放列表后重置为「默认列表」](preview-last-playlist-reset.png)

### 2027-01-02：底部工具栏与速度/音域行上下位置对调

- `render_root` 的本地内容排列由「播放列表 → 播放控制 → 进度条 → 倍速/音域/延迟补偿行 → 通道区 → 底部工具栏」调整为「播放列表 → 播放控制 → 进度条 → 底部工具栏 → 倍速/音域/延迟补偿行 → 通道区」。
- 底部工具栏（加载键位、保存键位、重置键位、当前键位名、NTP、定时输入与按钮）现在位于原来的速度行上方；速度行（倍速、目标音域、延迟补偿、展开通道、当前文件名）位于其下方。「展开通道」后的通道折叠区仍紧贴速度行，展开时显示在速度行与状态栏之间。
- 仅调整布局顺序，未改动任何按钮/输入框的行为、尺寸、阴影、间距与状态逻辑；窗口高度不变。调试版真实窗口截图见下，39 项单元测试通过。

![工具栏与速度行位置已对调](preview-tool-row-order.png)

### 2027-01-02：倍速改为按钮 + Picker 菜单，提供 2.0× 到 0.5× 的档位

- 倍速控件从播放控制行「试听模式」右侧的白底宽 `NumberInput` 改为与「随机播放」按钮同款的 GPUI Kit `Button`：使用默认白底样式、`shadow_xs`、`with_size(Size::Medium)`、左 `Gauge` 速度表图标（与倍速内容匹配，替换原来的 `ChevronsUpDown`），按钮文字为 `倍速 {当前值:.1}×`。
- 点击按钮用 `dropdown_menu_with_anchor(Anchor::TopLeft, ...)` 弹出 Picker 菜单：`label("播放倍速")`、分隔线、四个 `PopupMenuItem` 选项依次为 `2.0×`、`1.5×`、`1.0×`、`0.5×`，当前档 `checked(true)` 显示 ✓。点击选项调用新增的 `set_speed_preset(speed, cx)`：更新 `config.speed`、调用 `engine.set_speed(speed)`、`save_config_quiet` 保存 `Speed`，并 Toast「播放倍速 · 2.0×」；按钮文字随 `config.speed` 更新。
- 下方速度行仍从「目标音域」开始，后面是延迟补偿、展开通道与当前文件名；它不再含倍速输入框。旧的隐藏 `speed_input` / `speed_slider` 状态保留在 `AppView` 中但不再渲染，由新按钮取代交互入口。
- 调试版真实窗口验证：按钮左侧为 `Gauge` 速度表图标，按钮文字为「倍速 当前值×」；点击后菜单显示标题「播放倍速」、四项 2.0× / 1.5× / 1.0× / 0.5×，当前档带 ✓（截图记录为 2.0× 选中态）。选择其他档位后菜单关闭，按钮文字、Toast 与测试配置 `Speed` 同步更新。截图见下；39 项单元测试通过。

![倍速按钮与 Picker 菜单](preview-speed-in-toolbar.png)

### 2027-01-02：倍速按钮前移到「下一曲」之后、播放模式按钮之前

- 在 `render_transport_row` 中，把「下一曲」后的临时空白 `div().w(px(2.))` 换成与其它工具栏一致的 `Self::render_toolbar_separator()`（1px × 19px，`BORDER` 颜色，左右 `mx_1`）。
- 整段 `speed-menu` 按钮（`Gauge` 图标、倍速文字与 Picker 菜单）从「试听模式」后面移到该分隔线之后、`mode-cycle`（播放模式）按钮之前。新的播放控制行顺序为：`上一曲 → 播放/暂停 → 停止 → 下一曲 → 竖分隔线 → 倍速 → 播放模式 → 单音模式/和弦分解 → 试听模式 → 弹性留白 → F12 状态`。
- 倍速按钮的样式、`Gauge` 图标、Picker 菜单四档（2.0× / 1.5× / 1.0× / 0.5×）、`set_speed_preset` 的逻辑均未改动。调试版真实窗口验证：分隔线可见，`倍速 1.0×` 按钮位于其右侧、`单曲循环` 按钮左侧；截图见下。39 项单元测试通过。

![倍速按钮位于分隔线后、播放模式按钮前](preview-speed-position.png)

### 2027-01-02：目标音域/延迟补偿移至底部工具栏，NTP 与定时行下移

- 将「目标音域 最小↔最大」组、其后的竖分隔线与「延迟补偿」组从 `render_speed_pitch_row` 整体移入 `render_bottom_row`，紧接在 `加载键位 / 保存键位 / 重置键位` 和当前键位名之后，即红圈所指位置。目标音域与延迟补偿的标签、NumberInput 尺寸（100/108px）、浅灰样式、范围与原有回调全部不变。
- 1080px 宽度下把两组控件同时塞入底部工具栏后，右侧 NTP/定时会被挤出窗口（实测被裁切），因此把 **NTP 状态胶囊、竖分隔线、「定时」标签、定时输入框、定时按钮** 整组移到下一行左侧（原目标音域/延迟补偿所在行）；同行的右侧仍是竖分隔线、「展开通道 / 收起通道」按钮与文件图标/文件名。NTP 时钟状态计算（`NtpClock::global()`、`ntp_text`、`toggle_schedule`）一并移入 `render_speed_pitch_row`。
- 调整后的两行：① `加载键位 / 保存键位 / 重置键位` + 当前键位名 + `目标音域` + `延迟补偿`；② `NTP 状态` + `定时输入 / 定时按钮` + 弹性留白 + `展开通道` + 当前文件名。通道折叠区仍紧接在第二行下方。已移除底部行多余的 `div().flex_1()`；`render_bottom_row` 的 window 参数改名为 `_window`。
- 调试版真实窗口（1080×660 与最小 1000×600）验证：目标音域、延迟补偿、NTP、定时输入与定时按钮全部完整显示，无截断；截图见下。39 项单元测试通过。

![目标音域和延迟补偿已移到键位名之后，NTP/定时下移一行](preview-pitch-latency-moved.png)

### 2027-01-02：目标音域改用 GPUI Kit Slider 的 Range 模式

- 移除目标音域的最小/最大两个 `NumberInput` 及中间的 `↔` 文本；改为 `SliderState` + `Slider` 的 Range 双滑块：`SliderState::new().min(0.0).max(127.0).step(1.0).default_value((config.pitch_min as f32, config.pitch_max as f32))`，在底部工具栏的「目标音域」标签后以 `168px` 宽度显示，右侧用 Consolas `11.5px` 实时显示 `最小 ↔ 最大`（如 `48 ↔ 83`）。
- 新增 `AppView.pitch_range_slider: Entity<SliderState>`，并删除旧的 `pitch_min_input` / `pitch_max_input` 字段、初始化与 InputEvent 订阅；Range Slider 的 `SliderEvent::Change | Release` 将 `SliderValue::Range(start, end)` 四舍五入为 `u8` 并限制在 0–127 内，更新 `config.pitch_min/max`、调用 `engine.set_options(config.options())`、保存配置并刷新只读数值。`SliderValue` 自身保证 start ≤ end，额外做一次 min/max 交换防护。
- 切换键位预设时调用新的 `sync_pitch_slider(window, cx)`（原 `sync_pitch_inputs`）把预设音域写回 Range Slider 的两个滑块。范围仍为 `0–127`、步进 `1`，只影响智能移调范围。
- 调试版真实窗口验证：默认 `48 ↔ 84`；点击轨道高端后最大值变为 `110`，读数变为 `48 ↔ 110`，测试配置 `PitchMin=48`、`PitchMax=110`，证明拖动/点击与配置同步正常。截图见下；39 项单元测试通过。

![目标音域 Range Slider](preview-pitch-range-slider.png)

### 2027-01-02：底部功能区改为 GPUI Kit GroupBox 左中右三块

- 将原来的两行工具控件合并为一行三个并排的 GPUI Kit `GroupBox`（默认 Normal 变体加自定义白底 `SURFACE`、1px `BORDER_SOFT` 边框、8px 圆角、`shadow_xs`、`pt_1 px_2 pb_2` 紧凑内边距、`gap_1`），每块都有 10.5px 半粗体灰标题：
  - 左「键位」：第一行 `加载键位` / `保存键位` / `重置键位`（按钮间距改为 `gap_1`），第二行显示当前键位名。
  - 中「音域 · 延迟 · 定时」：第一行目标音域双滑块 Range Slider（宽度从 168 调为 150px 以适配三栏）、`48 ↔ 84` 读数、竖分隔线、延迟补偿 NumberInput；第二行 NTP 状态胶囊、竖分隔线、`定时` 标签、定时输入框与 `定时/取消定时` 按钮。
  - 右「通道与信息」：第一行 `展开通道 / 收起通道` 按钮，第二行文件图标 + 当前文件名（省略号截断）。右侧栏宽 200px、左侧栏宽 292px，中间栏弹性占用剩余宽度。
- 新函数 `render_control_groups` 取代原 `render_bottom_row` / `render_speed_pitch_row` 两个行函数，`render_root` 只保留一次调用；`render_channels_collapsible` 仍紧随三块下方。所有按钮、Range Slider、NTP/定时输入与通道展开逻辑沿用原有代码，未改动行为。
- 调试版真实窗口验证：1080×660 下左中右标题与全部控件完整显示；最小 1000×600 下三栏也完整不溢出，截图见下。39 项单元测试通过。

![底部 GroupBox 左中右三块](preview-control-groups.png)

### 2027-01-02：通道按钮移到播放控制行，文件信息移到状态栏

- 把 `channels-toggle` 按钮（展开/收起通道）从右侧「通道与信息」GroupBox 移到 `render_transport_row` 的 `试听模式` 按钮之后、弹性留白/F12 状态之前，即红圈位置。按钮样式、Chevron 图标与 `channels_expanded` 切换逻辑不变；展开后按钮文案从「展开通道」变为「收起通道」，通道条继续显示在两个 GroupBox 下方。
- 把 `current_file` 的 `FileText` 图标与文件名从右侧 GroupBox 移到底部状态栏右侧、BPM 之前（绿圈位置）。信息槽宽 170px，`justify_end()` 使文本靠近 BPM，`min_w_0`/`overflow_hidden`/`truncate` 保留省略号截断；无已载入文件时仍显示「未选择文件」。
- 右侧 GroupBox 的内容已全部移出，因此删除 `info_group` 及外层右栏，底部保留左「键位」与右侧自适应宽度的「音域 · 延迟 · 定时」两个 GroupBox。
- 调试版真实窗口验证：播放控制行中 `试听模式` 右侧显示 `展开通道`，点击后切换为 `收起通道` 并显示通道条；状态栏右侧 `FileText 星河练习曲` 紧邻 `BPM: 96 | 4/4` 左侧。39 项单元测试通过。截图见下（展开态）。

![通道按钮位于试听模式右侧、文件信息位于状态栏 BPM 前](preview-toggle-status-expanded.png)

### 2027-01-02：底部改为参考图的单行圆角工具栏

- 将两个并排 GroupBox 改为**一个无标题的横向 GPUI Kit `GroupBox`**：白底 `SURFACE`、1px `BORDER_SOFT` 边框、8px 圆角、`shadow_xs`、`p_2` 内边距；内部只有一条 `h_flex` 行，按参考图用 `render_toolbar_separator()` 竖线分成四段：
  - 左段：`加载键位` / `保存键位` / `重置键位` 三个按钮；当前键位名从单独一行移入「加载键位」的 tooltip。
  - 音域段：`音域` 标签 → 数值读数（如 `48 ↔ 84`）→ 宽 120px 的 Range Slider（双滑块）。
  - 延迟补偿段：原来的 11px 标签 + NumberInput + `ms`，保持浅灰无边框外观。
  - 定时段：NTP 胶囊、`定时` 标签、100px 定时输入框、`定时 / 取消定时` 按钮全部排在同一行。
- 移除了 GroupBox 的标题、左右栏容器及两行布局。下方状态栏保持原样（左侧状态提示，右侧文件信息 + BPM + 权限入口）；通道展开按钮仍在播放控制行的「试听模式」右侧。
- 调试版真实窗口验证：1000×740 与 1080×660 下单行工具栏全部控件完整显示、不溢出；截图见下。39 项单元测试通过。

![底部单行圆角工具栏](preview-bottom-dock.png)

### 2027-01-02：音域区改为只读显示

- 从底部单行工具栏的音域段移除 `Slider`（120px Range 双滑块），只保留 11px「音域」标签与 11.5px Consolas 的当前范围读数（例如 `音域 48 ↔ 84`）。读数后面直接是竖分隔线与延迟补偿段。
- 删除 `AppView.pitch_range_slider` 字段与 `SliderState` 创建代码、`SliderEvent` 订阅、`sync_pitch_slider` 同步方法，以及切换键位预设时的同步调用；音域不再有任何界面设置入口。
- 音域仍由 `config.pitch_min/pitch_max` 驱动显示，加载键位预设时自动设为对应范围（FF14 `48–84`、燕云十六声 `48–83`），`engine.set_options(config.options())` 继续按该范围做智能移调；配置文件中的 `PitchMin` / `PitchMax` 字段保留。
- 调试版真实窗口验证：工具栏显示 `音域 48 ↔ 84 | 延迟补偿 …`，滑块不再出现；39 项单元测试通过。截图见下。

![音域只显示当前范围，没有滑块](preview-pitch-display-only.png)

### 2027-01-02：单音模式 / 和弦分解按钮加上图标

- 在 `decompose_button` 的 `.label(...)` 前增加 `.icon(...)`：`config.decompose == true` 时使用共享 Lucide 图标 `gpui_kit::assets::IconName::Music`（双音符，对应和弦分解），否则使用 `gpui_kit::assets::IconName::Music2`（单个带符尾音符，对应单音模式）。
- 图标位于按钮文字左侧，随模式切换同步变化；按钮的选中 Primary 黑色样式、点击切换、`toggle_decompose` 与 `config.decompose` 保存逻辑不变。
- 调试版真实窗口验证：默认单音模式显示单音符图标 +「单音模式」；`Decompose=1` 时显示双音符 +「和弦分解」。39 项单元测试通过。

![单音模式按钮带单音符图标](preview-mode-single.png)

![和弦分解按钮带双音符图标](preview-mode-chord.png)

### 2027-01-02：定时与 NTP 顺序互换，最右端 Toggle 加状态文字

- 底部单行工具栏中，延迟补偿后的顺序改成 **`定时` 标签 → 定时输入框 → `定时 / 取消定时` 按钮 → NTP 状态胶囊**（NTP 原先在前）。
- 最右端的 GPUI Kit 按钮式 Toggle 仍通过 `div().flex_1()` 始终靠右；新增随状态变化的文字：未展开显示「打开通道」+ `ChevronDown`，展开后显示「收起通道」+ `ChevronUp`。`Toggle::…checked(self.channels_expanded).label(...).icon(...).on_click(...)`，点击仍切换 `channels_expanded` 并驱动 `Collapsible`。
- 为在 1000px 宽度下容纳 Toggle 的状态文字且不挤压定时输入框，底部工具栏行间距从 `gap_2` 调为 `gap_1`。
- 调试版真实窗口验证：1080×660 与 1000×740 下 NTP 在定时控件右侧，Toggle 仍贴最右；点击后文字从「打开通道」变「收起通道」且通道条展开。39 项单元测试通过。
+
![底部最右端 Toggle 显示打开通道](preview-channel-toggle.png)
+
![点击后显示收起通道并展开](preview-channel-toggle-on.png)
+
### 2027-01-02：通道 Toggle 文字前增加滑块图标

- 在底部最右端 `channels-toggle` 的 `Toggle` 中，于 `.label(...)` 之前加入 `.icon(gpui_kit::assets::IconName::SlidersHorizontal)`。现在按钮从左到右为：滑块图标 → 状态文字（未展开「打开通道」/ 展开「收起通道」）→ `ChevronDown/ChevronUp` 箭头。
- 图标与文字之间在标签字符串前保留一个空格以留出间距；Toggle 的浅灰圆角按钮态、`checked(self.channels_expanded)`、`on_click` 状态切换与 `div().flex_1()` 最右对齐均保持不变。
- 调试版真实窗口验证：1000×740 下按钮仍完整位于底栏最右端；点击后文字从「打开通道」切换到「收起通道」且通道条展开。39 项单元测试通过。

![通道 Toggle 文字前的滑块图标](preview-channel-toggle.png)

![展开后显示收起通道](preview-channel-toggle-on.png)

### 2027-01-02：新增 WebAssembly（Web）界面预览

- 抽出库入口 [`src/lib.rs`](../src/lib.rs)，新增 [`src/web.rs`](../src/web.rs)：使用 GPUI Kit `WebPlatform` 的单线程 WASM 路径，以 `wasm-bindgen` 的 `run()` 启动共享 `AppView`；加载内嵌的 Inter、JetBrains Mono、Noto Sans SC 与 IBM Plex Sans 字体，并应用与桌面版相同的主题。`Cargo.toml` 增加 `cdylib`/`rlib` 库目标和 `wasm32` 依赖，桌面专属依赖与 `windows_subsystem` 按目标平台门控；`build.rs` 只在 Windows 目标写入图标资源。
- 为不可用能力增加 `*_web.rs` 安全占位与 `#[cfg(target_family = "wasm")]` 分支：Windows 窗口枚举 / 按键注入、全局 F12、MIDI 合成器试听、NTP 与在线搜索 / 下载不执行；本地 MIDI / 键位文件对话框和导入、导出给出明确的「Web 版暂不支持…」提示。Web 端状态显示「F12 不可用」，不伪报占用。后台播放线程未启动，界面暂时只做预览。
- 新增 `scripts/build-web.ps1`：以 `wasm32-unknown-unknown`（8 MB 栈）构建、调用 `wasm-bindgen 0.2.132` 生成 ES 模块，并组装 `dist/web/`；应用使用的 SVG 图标通过 `gpui_kit_assets::icon_assets!` 编译期内嵌，不依赖运行时图标请求或 CDN。新增 `web/index.html`、`web/main.js`、OFL 字体与 `web/README.md` 说明。
- 验证：Edge 159（headless、SwiftShader WebGL2）在 1622×1036 视口下加载成功，无 WASM panic；点击底部 Toggle 后按钮变为「收起通道」并显示「通道1」，点击「导入文件」后底部提示「Web 版暂不支持导入本地 MIDI 文件」。Windows `cargo test` 仍为 39 项通过。注意 Python 3.12 自带 `http.server` 需加 `--protocol HTTP/1.1`，推荐命令见上文「Web 版」。

![WebAssembly 版初始界面](preview-web.png)

![WebAssembly 版通道展开](preview-web-channels.png)

![WebAssembly 版不支持本地导入提示](preview-web-unsupported.png)

### 2027-01-02：Web 版正文字重调粗

- 把 Web 版原来只有 100 字重的 `Noto Sans SC Thin` 换成 Noto Sans SC 的 Regular / Medium / SemiBold / Bold 四个静态字重（400 / 500 / 600 / 700），并由 `src/web.rs` 随 WASM 内嵌。`src/theme.rs` 的 Web 字体族改为 `Noto Sans SC`，GPUI 的字体权重匹配现在会为普通正文、控件标签和弹层标题分别选择真实字面，而不是让所有文字都回退到 Thin。字形覆盖界面文本与常用简体字集；最终 WASM 为 22.07 MB。
- 重新在 Edge 159 headless WebGL2 下验证 1622×1036 与 1000×740 两个视口：布局完整、无 Noto 字体加载/匹配警告，通道展开与「暂不支持导入本地 MIDI 文件」提示正常。相同分辨率下 1622×1036 截图的深色像素由 9266 增至 13610（约 +47%），正文明显更清晰。`docs/preview-web*.png` 与 `web/README.md` 已同步更新；Windows `cargo test` 仍为 39 项通过。

### 2027-01-02：Web 版支持本地 MIDI 导入与真实播放进度

- **导入**：`src/web.rs` 增加 `enqueueMidiImport(name, bytes)`，`web/main.js` 新增 `__goMidiChooseMidiFiles()` 和一个 `multiple` 的浏览器文件输入框（接受 `.mid` / `.midi`）。`AppView::import_midi_files` 点击后打开系统文件选择器，JS 读取 `File.arrayBuffer()` 并放入 WASM 队列；33 ms 的 UI 轮询用 `MidiFile::from_bytes` 解析到 `midi_cache`，再以虚拟路径 `Web MIDI/<文件名>` 加入播放列表。非 MIDI 文件、超限/失败解析会 toast 提示，不再显示「暂不支持导入本地 MIDI 文件」。
- **播放**：新增 `Engine::web_tick`，由 `poll_runtime` 每 33 ms 驱动单线程 WASM 状态机，真实推进 `current_time`、进度条、倍速、AB 循环、点击跳转和自然结束（会触发原 `completion_seq` 的播放完成 / 单曲循环 / 列表续播逻辑）。`AppView::track_available` 让 Web 上缓存中的曲目可被上一曲 / 下一曲 / 初始播放识别；`ConfigStore::save` 在 wasm 上 no-op，导入后不再出现「保存配置失败」toast。普通模式仍不会向任何游戏窗口发送按键。
- **试听**：Web 版「试听模式」改为浏览器 WebAudio 振荡器合成（note on/off、力度包络、音频上下文只允许在用户手势后解锁）；音频上下文在 `main.js` 的页面 pointerdown / keydown 时恢复，断点 seek 与停止会静音所有声部。Windows 版仍使用原来的 Windows MIDI 合成器。
- **验证**（Edge 159 headless SwiftShader WebGL2，1622×1036 与 1000×740）：通过真实浏览器文件选择器载入 `dist/samples/星河练习曲.mid`，曲目行显示 `00:19 · 184 音符 · 5 音轨`；点击播放约 2.6 秒后时间到 `00:03`，暂停后 1.2 秒截图完全一致；点击进度条约 50% 处跳到 `00:10`，点击尾端后到 `00:19` 并 toast「播放完成」。开启试听后 1.8 秒内统计到 53 次 WebAudio note on/off 事件，控制台无 JS/WASM 错误。WASM 为 22.37 MB，Windows `cargo test` 仍为 39 passed。

![Web 版导入本地 MIDI 曲目](preview-web-import.png)

![Web 版播放中：进度推进](preview-web-playing.png)

![Web 版 WebAudio 试听模式](preview-web-audition.png)

### 2027-01-02：Web 版实现 MidiShow 在线搜索与下载

- 去掉 `online::search` / `online::download` 的 wasm 占位：`src/app/online.rs` 新增异步 `web_search` / `web_download`，使用浏览器 `fetch` 访问同一个社区中转 API（`/api/search`、`/api/fetch` 与返回的 MIDI 文件 URL；该服务的 CORS 允许当前页面来源）。搜索仍由原 `online_request_seq` 防止旧请求覆盖新结果。
- 下载路径由 `cx.spawn` 异步等待：校验 `MThd` 头、用 `MidiFile::from_bytes` 解析后写入页面内存 `midi_cache`，虚拟路径为 `Web MIDI/<清洗后的曲名> [<id>].mid`，加入所选播放列表；当前列表会立即载入，其它列表只加入并向 toast 确认。原「已下载」匹配、跳转当前内容载入、Tag 编号与播放逻辑继续复用。`Cargo.toml` 为 wasm 目标增加 `wasm-bindgen-futures`、`js-sys` 与 `web-sys` 的 Request/Response/RequestInit 等特性。
- **验证**（Edge 159 headless，1622×1036）：点击「联网内容」输入 `星` 并回车，显示 20 条结果（首条 `星之所在`）；点击首行「下载」→「默认列表」，约 3 秒后该行变为绿色「✓ 已下载」，底栏显示 `星之所在 [15301] BPM:80 | 4/4`；点击「已下载」跳回当前内容，显示 `星之所在 15301 · 02:59 · 888 音符 · 3 音轨`，点击播放 1.8 秒后进度到 `00:02`。控制台无 JS/WASM 错误。WASM 22.43 MB，Windows `cargo test` 39 passed。

![Web 版 MidiShow 搜索结果](preview-web-online-search.png)

![Web 版在线下载后显示已下载与当前曲目信息](preview-web-online-download.png)

![Web 版下载到当前播放列表并开始播放](preview-web-online-loaded.png)

### 2027-01-02：顶部新增「AI相关内容」Tab

- 在共享 `AppTab` / `TabBar` 中新增第三个标签「AI相关内容」，位于「联网内容」右侧；选中索引、点击分发、顶部右侧说明与状态栏都补齐第三个分支。桌面版与 Web 版共用同一渲染代码，因此两边同时生效。
- 新增 AI 内容占位页：顶部为「AI相关内容」标题与「敬请期待」标记，主体为带 `Bot` 图标的留白卡片和「这里将展示与 AI 相关的功能与内容。」说明，便于后续接入具体 AI 功能。
- 验证：Web 版在 Edge 159 headless WebGL2、1622×1036 与 1000×740 视口下确认 Tab 位置在「联网内容」之后，点击可切换到占位页并正常切回「当前内容」「联网内容」；桌面 Release 已重建为 20,583,936 字节并完成启动/关闭冒烟验证，Windows `cargo test` 仍为 39 passed。

![顶部新增「AI相关内容」Tab](preview-web-ai-tab.png)

### 2027-01-02：AI相关内容页支持上传歌曲生成 MIDI

- 「AI相关内容」不再是占位页：点击「上传歌曲」打开浏览器文件选择器，支持 MP3 / WAV / OGG / FLAC / M4A（最长 10 分钟）。主线程用 `AudioContext` 解码为 22.05 kHz 单声道，模块 Worker (`web/ai-transcribe-worker.js`) 在浏览器本地运行 Spotify Basic Pitch 1.0.1 神经网络模型，识别音符后编码为单轨 120 BPM MIDI。音频不会上传到服务器；首次分析会从 jsDelivr 加载 Basic Pitch / TensorFlow.js 与模型，因此需要联网。
- Web 端新增 `aiTranscriptionStarted / Progress / Finished / Failed` wasm 导出事件与 `AppView.ai_transcription` 状态：上传后显示识别进度，完成后进入「MIDI 已生成，要放到哪个列表？」界面，并显示文件名、音符数、时长与来源。点击「选择播放列表」弹出与在线下载相同的播放列表菜单（`选择播放列表` → `默认列表 · N 首`）；选择当前列表会立即载入，选择其它列表则只加入该列表，完成后显示「已加入『…』」提示。
- AI 生成的 MIDI 通过 `MidiFile::from_bytes` 解析后存入 `midi_cache`，虚拟路径为 `AI MIDI/<文件名> (AI).mid`；加入当前播放列表后可直接播放。生成结果是实验性转录，可能包含识别误差。桌面版目前显示提示「AI 音乐转 MIDI 目前仅在 Web 版可用」。
- **验证**（Edge 159 headless WebGL2，1622×1036）：上传 4 秒合成旋律 `ai-test-melody.wav`，界面显示「分析中 8%」与进度条；任务完成后显示 `ai-test-melody (AI).mid · 15 个音符 · 时长 00:04`，点击「选择播放列表」出现 `默认列表 · 0 首` 菜单项，选择后当前列表显示 `AI MIDI · 00:04 · 15 音符 · 1 音轨`，点击播放 1.9 秒后进度为 `00:02`。控制台无 JS/WASM 错误。WASM 22.49 MB，Windows `cargo test` 39 passed。

![AI 音乐转 MIDI 上传页](preview-web-ai-upload.png)

![AI 正在识别歌曲与进度](preview-web-ai-progress.png)

![AI 生成 MIDI 后选择播放列表](preview-web-ai-menu.png)

![AI 生成的 MIDI 加入播放列表并播放](preview-web-ai-saved.png)

### 2027-01-02：Windows 桌面版支持 AI 音乐转 MIDI

- 桌面版「AI相关内容」接入原生转录：`AppView` 新增 `ai_native_rx` 与 `poll_ai_native`，点击「上传歌曲」使用异步 `rfd` 文件选择器（MP3 / WAV / OGG / FLAC / M4A / AAC / AIFF / CAF / MP4 / MOV / MKV / WebM），在 `go-midi-ai` 后台线程执行解码与识别，完成后沿用 Web 版的「MIDI 已生成，要放到哪个列表？」界面和播放列表下拉菜单。
- 新增 `src/app/ai_native.rs`：`basic-pitch-cli` 的 symphonia / rubato 链路把音频解码并重采样为 22.05 kHz 单声道，`basic-pitch-rs 0.2.1` 的纯 Rust tract 后端加载内嵌 Spotify Basic Pitch 模型，不需要 Python 或联网。`ProgressBackend` 包装 `TractBackend`，每完成一个推理窗口回报真实进度；Windows 端最多使用 4 个线程。音频超过 10 分钟、空音频、未识别到音符时给出明确失败提示；生成的 MIDI 经 `finish_ai_transcription` 复用缓存、重名编号和播放列表菜单逻辑，路径为 `AI MIDI/<源文件名> (AI).mid`。
- Windows 版文案改为「本机识别 / 内置 Spotify Basic Pitch 模型，可离线分析」；Web 版仍使用浏览器 Worker 和首次联网加载模型，文案与能力边界保持不变。`Cargo.toml` 仅为非 wasm 目标新增 `basic-pitch-rs` / `basic-pitch-cli` 依赖，不会给 Web 引入原生推理依赖；同一提交重建了 Web 包，WASM 23,584,947 字节，Edge 159 headless 重新加载通过。
- **验证**（Windows 原生窗口，DPI-aware 实际点击，`GO_MIDI_NO_ELEVATE=1`、`GO_MIDI_DISABLE_INPUT=1`）：上传 4 秒合成旋律后捕获到「正在识别音符… 10%」进度页；随后显示 `ai-test-melody (AI).mid · 8 个音符 · 时长 00:04`。点击「选择播放列表」弹出「把 MIDI 放到哪个列表？」菜单，选择 `默认列表 · 0 首` 后当前列表显示 `AI MIDI · 00:04 · 8 音符 · 2 音轨`，状态栏提示已加入播放列表；点击播放后到达 `00:04 · 播放完成`。新增 `ai_native::tests::transcribes_melody_to_valid_midi`，全量 `cargo test` **40 passed**。桌面 Release 41,129,984 字节，构建耗时 11m 45s。

![Windows 桌面版 AI 音乐转 MIDI 上传页](preview-desktop-ai-upload.png)

![Windows 桌面版本机识别进度](preview-desktop-ai-progress.png)

![Windows 桌面版生成 MIDI 后选择播放列表](preview-desktop-ai-menu.png)

![Windows 桌面版中已载入 AI 生成的 MIDI](preview-desktop-ai-loaded.png)

### 2027-01-02：AI 转 MIDI 改为三步 Stepper 流程

- 沿用 GPUI Kit `Stepper` 重做「AI相关内容」页：顶部固定显示「① 上传文件 → ② 开始转换 → ③ 选择保存到的列表」，`selected_index` 随状态切换（Idle 为 0；已选/转换中/失败为 1；已生成 MIDI 为 2），当前步骤标签加粗；Windows 与 Web 共用同一份渲染与状态机。
- 新增 `AiTranscriptionState::Selected { source_name }`。选中文件后不再自动开始转换，而是停在第二步显示文件名、「开始转换」与「重新上传」。`start_ai_conversion` 才启动任务；失败状态保留已选来源，提供「重新开始转换」「重新选择文件」。转换中仍如实显示进度条、阶段文字与百分比，完成后进入「MIDI 已生成，选择保存到的列表」。
- Windows：选择器改为 `select_native_ai_audio` 只记录路径到 `ai_native_source_path` 并进入 Selected，点击「开始转换」后才通过 `spawn_native_ai_transcription` 启动 `go-midi-ai` 后台线程；失败后用同一路径重试。Web：新增 `aiTranscriptionSelected` wasm 导出与 `__goMidiStartAiTranscription` JS 入口，`main.js` 在文件选择后仅保存 `aiSelectedFile` 并上报文件名，开始按钮才调用 `transcribe`；成功后清空待选文件，失败时保留以便重试。
- **验证**（Windows 调试构建真实窗口 / Edge 159 headless WebGL2，1622×1036）：Windows 点击「上传文件」选择 `ai-test-melody.wav` 后停在 Step 2（高亮 2、状态「文件已就绪」，未开始推理）；点击「开始转换」捕获到「正在识别音符… 10%」；完成后 Step 3 三项连线并高亮，显示 `ai-test-melody (AI).mid · 8 个音符 · 时长 00:04`，选择「默认列表 · 0 首」后显示「已加入『默认列表』」并载入当前列表。Web 同样确认上传后停在 Step 2，点击「开始转换」后先到 8% 进度再完成，Step 3 显示 15 个音符并可通过「选择播放列表」→「默认列表」保存。全量 `cargo test` **40 passed**；Web 构建 22.55 MB。

![Windows Stepper 第一步：上传文件](preview-desktop-ai-upload.png)

![Windows Stepper 第二步：已上传等待开始转换](preview-desktop-ai-selected.png)

![Windows Stepper 第三步：选择保存到的列表](preview-desktop-ai-menu.png)

![Web Stepper 第二步：点击开始转换](preview-web-ai-selected.png)

![Web Stepper 第三步：选择保存到的列表](preview-web-ai-menu.png)

### 2027-01-02：AI 生成结果拆分为主旋律 / 伴奏两音轨并保存到 midishow

- **两音轨输出**：Web 与 Windows 两端的 AI 转换器都改为 Format 1、恰好两个音轨的 120 BPM MIDI：`Melody`（主旋律，通道 0，含 tempo 与音轨名元事件）和 `Accompaniment`（伴奏，通道 1，含音轨名元事件）。实现轻量 skyline 启发式：按开始时间排序，同一时间最高的音作为主旋律，正在主旋律持续期间出现的较低音归入伴奏；新主旋律开始时可继续接替。这是主旋律/伴奏的启发式拆分，并非真正的音源分离。
- **识别阈值**：Web Worker 的 `outputToNotesPoly` 从手写的 `0.25 / 0.25 / 5` 改为 Basic Pitch 默认的 `0.5 / 0.3 / 5`，与 Windows 原生默认一致，减少低置信度鬼音；4 秒测试旋律的 Web 结果从 15 个音符降到 10 个音符。
- **Web 实现**：`web/ai-transcribe-worker.js` 新增 `splitMelodyAndAccompaniment`、`encodeMidiTrack`；`notesToMidi` 输出 Header 为 Format 1 / 2 tracks 的双音轨文件，包含音轨名、独立通道、program change、tempo 与结束事件。Web 仍保存到页面内存的 `AI MIDI/<源文件名> (AI).mid`，刷新后清空。
- **Windows 实现与落盘**：`src/app/ai_native.rs` 的 `split_melody_and_accompaniment` 与 `notes_to_two_track_midi` 对应 JS 逻辑，替代 `transcription.to_midi()` 的 conductor+单轨输出；`finish_ai_transcription` 新增 `write_ai_midi_to_disk`，生成完成立即创建配置目录下的 `midishow`（默认即程序运行目录）并把文件写为 `<源文件名> (AI).mid`，已有同名文件时追加 ` (2)` 等编号；播放列表保存的是实际磁盘路径，重启后仍可载入。
- **界面说明**：Stepper 第一步和第二步提示拆分为主旋律与伴奏两个音轨；第三步在 Windows 显示「MIDI 已保存到 midishow 文件夹」，Web 显示暂存在页面内存。
- **验证（Web）**：Edge 159 headless WebGL2，1622×1036；单声部 4 秒测试旋律得到 10 个音符 / 2 音轨；另用合成的多声部测试音频（主旋律加和弦），20 个音符，打开音轨选择器可见 `01 · Melody（8 音符）`、`02 · Accompaniment（12 音符）`，直接证明两个音轨均非空。
- **验证（Windows）**：在隔离运行目录的真实窗口中上传多声部测试音频，生成 `ai-test-polyphonic (AI).mid`（20 音符、时长 00:03），页面提示已保存到 midishow；实际文件位于 `<运行目录>\midishow\ai-test-polyphonic (AI).mid`（253 字节）。解析文件得 Format 1 / 2 tracks / 480 PPQ，`Melody` 8 个 note-on、`Accompaniment` 12 个 note-on、note-off 数量对应。选择默认列表后配置记录该实际路径并显示 2 音轨，重启后仍能从 midishow 文件载入。
- **测试**：新增 `splits_chord_skyline_into_melody_and_accompaniment`，并扩展 `transcribes_melody_to_valid_midi` 校验两个音轨与名称；全量 `cargo test` **41 passed; 0 failed**。Web 构建 22.55 MB。

![Windows 版第三阶段：MIDI 已保存到 midishow 文件夹](preview-desktop-ai-midishow.png)

![Windows 版载入文件后显示 2 音轨及实际 midishow 路径](preview-desktop-ai-tracks.png)

![Web 版多声部测试结果：Melody 8 音符、Accompaniment 12 音符](preview-web-ai-track-parts.png)

![Web 版载入双音轨 AI MIDI](preview-web-ai-two-tracks.png)

### 2027-01-02：AI 转 MIDI 新增「修改与调整」步骤

- Stepper 改为四步：`上传文件 → 开始转换 → 修改与调整 → 选择保存到的列表`。新增 `AiTranscriptionState::Adjusting`，转换完成后先进入可调整草稿；点击「下一步：选择保存到的列表」后才进入原来的保存列表步骤。
- 新 `src/app/ai_editor.rs` 实现参考图布局的编辑器：左侧是深色钢琴卷帘（动态音高范围、黑白键行、按小节线划分的时间网格、主旋律红 / 伴奏绿音符，播放头为青色竖线），顶部是「播放 / 暂停」「跟随播放头」与当前秒数，底部是草稿名、音符数、音轨数和「下一步」按钮；右侧是「乐器」与「速度与小节」卡片。该版最初的播放仅推进播放头（静音），随后在下一条更新中改为真正播放声音。
- 右侧「乐器」显示 `Melody`、`Accompaniment` 与各自音符数；「速度与小节」显示检测 BPM/拍号，提供跟随演奏 / 固定速度切换、−2 / +2 / ×2 BPM、4/4 / 3/4 / 2/4 / 6/8 拍号下拉、回到开头、恢复默认速度与拍号。`AiEditorState` 在 `poll_ai_editor` 中（33 ms 轮询）推进播放头；点击「下一步」时 `encode_adjusted_midi` 根据选定 BPM 与拍号重写两音轨草稿（更新 tempo、time signature 元事件并保持两个音轨的音符），Windows 写回原 `midishow` 文件，Web 更新内存草稿。
- **Windows 验证**（隔离运行目录的真实调试窗口，1622×1036 同一量级窗口）：上传多声部测试音频并转换后进入第三步；卷帘显示红色 Melody 8 音符、绿色 Accompaniment 12 音符，右侧两轨计数正确；点击「播放」后播放头由 0 推进到 0.87 s，按钮文字变为「暂停」；点击 +2 与拍号菜单选择 3/4 后显示 122 BPM / 3/4，点击「下一步」进入第四步。此时 `midishow/ai-test-polyphonic (AI).mid` 由 253 字节变为 261 字节，解析得 Format 1 / 2 tracks，tempo 元事件为 122 BPM，拍号为 3/4，音轨仍为 Melody 8 note-on 与 Accompaniment 12 note-on。选择默认列表后，曲目信息栏显示 `BPM: 122 | 3/4`。
- **Web 验证**（Edge 159 headless WebGL2，1622×1036）：实际上传并转换多声部测试音频后出现第三步钢琴卷帘、右侧乐器计数与速度/拍号面板；点击底部「下一步：选择保存到的列表」后进入第四步，显示 20 音符、2 音轨并可继续选择播放列表。无 JS/WASM 控制台错误。新增 `ai_editor::tests::adjustment_rewrites_tempo_signature_and_note_duration` 验证重编码的 BPM、拍号、时值缩放和两个音轨；全量 `cargo test` **42 passed; 0 failed**。

![Windows 修改与调整步骤：钢琴卷帘、音轨与速度面板](preview-desktop-ai-adjust.png)

![Windows 播放头推进到 0.87 秒（旧版静音预览截图）](preview-desktop-ai-adjust-play.png)

![Windows 调整为 122 BPM、3/4 拍](preview-desktop-ai-adjust-tempo.png)

![Web 修改与调整步骤](preview-web-ai-adjust.png)

![Web 点击下一步后进入选择保存到的列表](preview-web-ai-adjust-next.png)

### 2027-01-02：AI 调整页播放可听、音轨 S / 静音与悬停淡化

- **真正播放 MIDI**：`AppView` 新增 `ai_preview_engine: Option<Arc<Engine>>` 与懒创建 `ensure_ai_preview_engine`，独立试听引擎开启 `set_audition_mode(true)` 并使用 1.0× 速度。点击「播放」会加载当前草稿（按当前 S / 静音过滤后的 `MidiFile` 克隆）、从播放头 `seek` 并 `play`；Windows 的试听走内置 GS Wavetable Synth，Web 在 `poll_ai_editor` 中额外调用预览引擎的 `web_tick()` 经 WebAudio 发声。开始试听前会停止主播放引擎的当前播放，避免两路声音重叠；暂停、换页、修改速度/拍号、确认导出时都调用 `stop_ai_preview_playback` / `engine.pause` 停止试听。
- **S（独奏）与静音**：`AiEditorState` 新增 `solo_track: Option<usize>`、`muted_tracks: Vec<bool>` 与 `hovered_track: Option<usize>`。每个乐器行尾部新增 `S` 按钮和扬声器按钮（`gpui-kit-assets` 的 `Volume2` / `VolumeX`，WebAssets 同步加入两个图标）：S 切换为只播放该音轨，静音按钮切换当前音轨；改变时保留当前播放头并重新加载过滤后的试听 MIDI，使声音即时变化。被静音或被 S 排除的音轨在卷帘中也会变淡。
- **悬停淡化与等宽切换**：乐器行使用 stateful `.id(...).on_hover(...)` 更新 `hovered_track`；卷帘给其它音轨音符设置低 opacity（目标音轨保持高亮，静音音轨额外变淡）。「速度与小节」的「跟随演奏 / 固定速度」按钮放入两个 `flex_1` 容器且按钮 `w_full()`，两按钮平均铺满整行。
- 编译检查：Windows `cargo check`、wasm `cargo check` 通过；全量 `cargo test` 为 **42 passed; 0 failed**。按用户要求，此轮未再执行 Windows / Web 四步界面流程实测。
- 调整页按钮统一使用更舒展的 Medium 高度：顶部「播放 / 暂停」「跟随播放头」、两个「速度与小节」切换、BPM 的 −2 / +2 / ×2、拍号、回到开头、恢复默认、工具行 S / 静音按钮均从 Small 提升为 Medium；「下一步」保持 Medium。

### 2027-01-03：AI 转 MIDI 第 2–4 步支持「上一步」

- AI Tab 顶部右侧、状态标签之前新增带左箭头的「上一步」按钮（`ai-step-back`），只在 `active_step > 0` 的三步显示。点击调用 `AppView::ai_step_back` 按当前状态回退。
- **第 2 步 → 第 1 步**：`Selected` / `Failed` 直接回到 `Idle`；`Working` 返回时放弃当前转换并清空待处理事件。Windows 丢弃 `ai_native_rx` 与源路径，旧工作线程的结果不会再写入界面；Web 调用 `__goMidiCancelAiTranscription` 中止当前 `fetch`、清空 `aiSelectedFile`，并递增 `aiRun` 令牌，旧转写流程在 await 之后检测到令牌不匹配即退出。Rust 侧同时清空 `take_web_ai_events()` 防止已入队事件恢复状态。
- **第 3 步 → 第 2 步**：停止试听并回到 `Selected { source_name }`（可再次点击「开始转换」），清除当前 editor；Windows 保留 `ai_native_source_path`，Web 转写完成后不再丢弃 `aiSelectedFile`，因此返回后可重新转换同一音频。
- **第 4 步 → 第 3 步**：确认时不再清空 `ai_edit`，回到 `Adjusting` 会恢复刚才的钢琴卷帘、原检测 BPM、已调 BPM/拍号、S/静音与播放头状态；`Adjusting` 新增 `added_to` 以在回退并再次确认时保留之前已加入的列表提示。若状态缺失则可从 `midi_cache` 重建 editor。`set_ai_adjustment_bpm` 的时值缩放改为以当前草稿 `midi.bpm` 为基准，确保确认后返回再次调 BPM 不会重复缩放。
- 回退时统一 `stop_ai_preview_playback`，不会遗留预览声音。Windows / wasm `cargo check` 与全量 `cargo test`（42 passed）通过；按要求不做四步界面实测。

### 2027-01-03：转 MIDI 后端切换为 MuScriptor

- **后端替换**：AI 转 MIDI 不再使用 Spotify Basic Pitch。识别由开源 [MuScriptor](https://github.com/muscriptor/muscriptor)（Kyutai × Mirelo，仓库 commit `2d8f328`，PyPI 0.4.0）完成；它是 Python/PyTorch 多乐器模型，因此桌面版与 Web 版都改为通过本机 MuScriptor HTTP 服务识别。移除 `basic-pitch-rs` / `basic-pitch-cli` 的 Cargo 依赖与旧 native 推理代码；新增 `base64` 依赖并给 `reqwest` 开启 `multipart`。
- **本地后台**：新增 `backend/muscriptor_server.py`，直接调用上游 `TranscriptionModel.load_model` 与 `create_app` 生成上游 FastAPI app，再套一层 `CORSMiddleware`（默认 `allow_origins=["*"]`）供浏览器访问；默认模型 `small`，支持 `--model`、`--device`、`--dtype`、`--port`。新增 `scripts/start-muscriptor.ps1`：首次运行在 `.venv-muscriptor` 安装 CPU PyTorch（`-TorchIndexUrl` 可换 CUDA 源）与 `muscriptor==0.4.0`，随后启动 `127.0.0.1:8222`；新增 `backend/requirements.txt` 和 `backend/README.md`。上游代码 MIT；模型权重为 Hugging Face gated 的 CC BY-NC 4.0，需要用户本人接受许可并设置 `HF_TOKEN`，脚本只提示、不绕过许可。
- **Windows 客户端**：重写 `src/app/ai_native.rs`。`go-midi-ai` 线程用阻塞 `reqwest` 的 multipart POST 上传音频到 `{GO_MIDI_MUSCRIPTOR_URL:-http://127.0.0.1:8222}/transcribe`（`detect_tempo=best-effort`，带稳定 `X-Client-Id`），逐行解析 MuScriptor SSE：`progress` 的 `completed/total` 映射到进度条，忽略音符流事件，`transcription_complete.data` base64 解码出完整 MIDI 后发送 `NativeAiEvent::Done`。连接失败、HTTP 503/413 等会转换成面向用户的错误提示。新增两个 Rust 单元测试覆盖进度转发和 MIDI base64 解码。
- **Web 客户端**：`web/main.js` 的 `transcribe` 改为 `fetch` POST `/transcribe` + `ReadableStream` SSE 解析，`AbortController` 响应「上一步」/取消；`transcription_complete` 的 base64 转为 Uint8Array 交给 `aiTranscriptionFinished`。默认后台地址 `http://127.0.0.1:8222`，可用 `globalThis.__GO_MIDI_MUSCRIPTOR_URL` 覆盖。删除 `web/ai-transcribe-worker.js` 并从 `scripts/build-web.ps1` 去掉拷贝；页面不再加载 jsDelivr / TensorFlow.js / Basic Pitch。保留浏览器上一步的 `aiRun` 令牌与 `aiSelectedFile` 保留逻辑，`aiWorker` 替换为 `aiAbort`。
- **行为与文案**：MuScriptor 可能输出多个乐器音轨，移除 Basic Pitch 时代强制拆成 Melody / Accompaniment 两轨的文案与推理。两步浏览器/桌面程序都会自动适配 `midi.tracks` 数量；第三步乐器列表、S / 静音、悬停淡化与试听直接作用于 MuScriptor 输出的音轨。UI、README、reference、web README 改为 MuScriptor 架构与本机后台说明，音频只发送到 localhost（最长 15 分钟，上游限制）。
- **准备与检查**：在隔离的 `.research/muscriptor-venv` 已安装 `muscriptor 0.4.0` + CPU `torch 2.16.0+cpu`，`muscriptor.server` 导入通过；`backend/muscriptor_server.py` 通过 `py_compile`。此时环境没有 `HF_TOKEN`/模型许可，因此没有下载权重或执行实际模型推理。`cargo check`（Windows/wasm）、Node 对 `web/main.js` 的模块语法检查与全量 `cargo test` 通过（42 passed; 0 failed）。按之前要求未做端到端界面实测。

### 2027-01-02：MuScriptor 源码 vendoring、自动后台与 large 模型

- **源码与 Rust 同仓库**：将上游 MuScriptor Python 包（`muscriptor/`、`LICENSE`、`pyproject.toml`、`README.md`，commit `2d8f328`，0.4.0）固定到 `third_party/muscriptor/`；新增 `UPSTREAM.md` 说明来源、commit 与许可。`backend/requirements.txt` 改为 `-e ../third_party/muscriptor`；`backend/muscriptor_server.py` 在导入前把 `third_party/muscriptor` 插入 `sys.path`，即使旧 venv 里装过 PyPI 版也使用仓库内的源码。`.venv-muscriptor` 通过 editable 安装指向 vendored 包。
- **按下「开始转换」自动启动后台**：重写 `src/app/ai_native.rs` 的启动路径。`ensure_backend(sender)` 在 `go-midi-ai` 工作线程中重用同一应用会话的 `ManagedBackend`；没有活跃后台时，按 exe 祖先目录、`GO_Midi-Rust`、`GO_MIDI_MUSCRIPTOR_ROOT` 等候选查找 `backend/muscriptor_server.py` 与 `.venv-muscriptor` 的 Python（也可由 `GO_MIDI_MUSCRIPTOR_PYTHON` 指定），先尝试 127.0.0.1:8222，被占用则向系统申请空闲端口，再以 `CREATE_NO_WINDOW` 启动 `--model large --parent-pid <桌面PID>` 的隐藏子进程。后台启动/加载模型期间 UI 显示「正在启动 MuScriptor large 本机后台并加载模型…」；Rust 轮询 `/health`（最长 900 秒）成功后才上传音频，失败时附带 `%TEMP%\go-midi-muscriptor-backend.log` 末尾。用户不再需要先手动运行服务或打开终端；多次转换复用已加载模型。
- **模型 large 与生命周期**：`DEFAULT_MODEL = "large"`，`backend/muscriptor_server.py` 与 `scripts/start-muscriptor.ps1` 默认也为 large；Rust 显式传 `--model large`，只有 `GO_MIDI_MUSCRIPTOR_MODEL` 调试覆盖才会变。新增 `GO_MIDI_MUSCRIPTOR_DEVICE` / `GO_MIDI_MUSCRIPTOR_DTYPE` 透传给 MuScriptor。子进程带 `--parent-pid`，Python watchdog 在桌面进程退出时结束后台。`/go-midi/info` 返回 bridge 身份与模型/设备配置用于诊断；`/health` 就绪前不接转录。
- **首次授权**：新增 `.env` 读取（仓库根、上层、`GO_Midi-Rust/.env`、cwd；`.env` 与 `.venv-muscriptor` 已加入 `.gitignore`），桌面 exe 从资源管理器启动时也能读取 `HF_TOKEN`。`scripts/start-muscriptor.ps1` 默认 large，新增 `-SetupOnly`（仅安装后退出）、`-DType`（`auto` 时省略参数）。`backend/README.md` 重写为 vendored 源码、large、许可证、自动启动、日志与环境变量说明。模型权重仍为 gated CC BY-NC 4.0，不随仓库分发。
- **范围**：按用户要求不再修改或构建 Web 端；本轮只构建和部署 Windows 桌面版。为给 5.5 GB 的 large 权重腾空间，清理了旧的 `target/debug` 与 `target/wasm32-unknown-unknown` 构建缓存（非源码）。
- **检查**：`backend/muscriptor_server.py` 通过 `py_compile` 与 `--help`（默认参数含 `--parent-pid`）；editable 安装确认 `muscriptor.__file__` 指向 `third_party/muscriptor/muscriptor/__init__.py`；脚本通过 PowerShell 语法解析。尚未进行真实 large 权重下载/推理（本机没有 `HF_TOKEN` 且模型许可待用户本人接受）。

### 2027-01-02：开始转换步骤新增运行设备与模型大小 Toggle

- **第二步 UI**：`Selected`（文件已上传、准备开始转换）页面在说明文字和「开始转换」按钮之间新增两块 GPUI Kit `ToggleGroup` 分段控件（参考图二的 Day / Week / Month 样式）：`运行设备` 为等宽的 `CPU` / `GPU` 两段，`模型大小` 为等宽的 `small` / `medium` / `large` 三段；均使用 `.outline().segmented().single()`，每个 `Toggle` 用 `flex_1()` 平分整组。默认选中 `CPU` 与 `large`；点击已选项不会取消选中。底部提示说明切换后下次开始转换自动重启后台。
- **持久保存**：`AppConfig` 新增 `ai_device: AiDevice`（CPU / GPU）与 `ai_model: AiModelSize`（Small / Medium / Large），`config.ini` 的 `[General]` 写入 `AIDevice=cpu|gpu`、`AIModel=small|medium|large`；旧配置缺字段时由默认值补齐。`set_ai_device` / `set_ai_model_size` 在点击 Toggle 时更新配置并 `save_config_quiet`。`defaults_match_the_product_spec` 断言默认 CPU+large，`config_roundtrips_all_fields_and_unicode_paths` 覆盖 GPU+small 的往返。
- **实际传递与后台重启**：`spawn_native_ai_transcription` 把当前 `config.ai_model` / `config.ai_device` 复制到 `go-midi-ai` 线程；`ai_native::transcribe_file` / `run` / `ensure_backend` 接收这两个枚举。`ManagedBackend` 现在记录 `model` 与 `device`：若与本次选择相同且 `/health` 正常则复用；若任一不同则先 `kill()` + `wait()` 旧后台再按新参数启动。启动命令行改为 `--model <选择> --device cpu|cuda`，不再读取 `GO_MIDI_MUSCRIPTOR_MODEL` / `GO_MIDI_MUSCRIPTOR_DEVICE`。GPU 选择且未设置 `GO_MIDI_MUSCRIPTOR_DTYPE` 时默认传 `--dtype float16`；CPU 不传 dtype，仍可用 `GO_MIDI_MUSCRIPTOR_DTYPE` 覆盖。启动阶段文字包含所选模型和 CPU/GPU。
- **Python 环境与 GPU**：为让 GPU 选项真正可用，把 `.venv-muscriptor` 重建为 Python 3.12.14（原 Scoop 默认 Python 3.15 没有可用的 PyTorch CUDA 轮子），安装 `torch 2.11.0+cu128` / `torchaudio 2.11.0+cu128` 与 vendored MuScriptor；`torch.cuda.is_available()` 为 True，检测到 1 个设备 `NVIDIA GeForce GTX 1650`。`backend/requirements.txt` 的 editable 路径改为 `./third_party/muscriptor`（从仓库根运行）；`start-muscriptor.ps1` 直接 `pip install -e <repo>/third_party/muscriptor`，避免 cwd 影响相对路径；README/backend README 同步说明 CPU/GPU 选择、配置字段、GPU 的 float16 默认与 4GB 显存风险。
- **检查与 GPU 探测**：`cargo check --release --lib` 通过；`cargo test --release --lib` 全量 **42 passed; 0 failed**（含新增配置字段往返断言）。重建后的 `.venv-muscriptor` 实测 `torch 2.11.0+cu128`、`torch.cuda.is_available() == True`，设备为 `NVIDIA GeForce GTX 1650`；用 `backend/muscriptor_server.py --model large --device cuda --dtype float16 --port 8233` 直接启动探测，约 7 秒 `/health` 200（权重已缓存，large 在 GPU 上以 float16 加载成功），探测后已停止服务；尚未在界面点选或测实际推理速度。本轮按要求不修改 Web 端。
- **选中态对比度修正**：主题的 `accent` 是 `#F1F3F5`，ToggleGroup 的 checked 样式几乎与白底融在一起。新增 `ai_option_toggle`：选中段使用 `ACCENT`（`#111827`）背景、白色 `SEMIBOLD` 文字；未选中段使用 `TEXT_SOFT` 中深灰文字，在白色分段轮廓中可一眼区分选中与未选中。

### 2027-01-03：乐器颜色去重与空音轨清理

- **唯一且分散的乐器颜色**：删除 `TRACK_COLORS` 4 色循环。新增 `TRACK_PALETTE`（23 个经色觉距离筛选的高对比度 RGB 颜色）与 `track_color(index, total)`：前 23 条音轨按优化后的固定顺序取色，前 8 色特意避开“第二个绿色/黄色”等近似色（红、蓝、黄、绿、紫、橙、青、粉……），不再让 drums 与 acoustic guitar 同时呈现绿色；超过 23 条时用黄金角 hue + 与固定调色板查重继续生成。钢琴卷帘音符与「乐器」侧栏色块共用该函数。单元测试 `unique_track_colors_and_empty_track_cleanup` 对 1–24 条音轨检查生成颜色集合无重复。
- **移除 0 音符音轨**：`MidiFile::remove_empty_tracks()` 会丢弃 `notes_by_track` 为空的轨道及对应 `tracks` 条目，重写剩余 `RawNote.track_index` 并重算 `total_notes`。`finish_ai_transcription` 在解析 MuScriptor MIDI 后先检查 `total_notes == 0`（为 0 时进入失败页并提示“没有识别到可用的音符”），否则调用 `remove_empty_tracks()` 再进入「修改与调整」。此时侧栏不会显示 0 音符的 `音轨 1`，底部草稿音轨数也会减少。
- **落盘也清理**：将 `encode_adjusted_midi` 提升为 `pub(crate)`，`finish_ai_transcription` 在 native 写盘前用它把已过滤音轨的 `MidiFile` 重编码为 `cleaned_bytes`，因此 midishow 中的文件、内存缓存和后续试听/确认使用的是同一组非空音轨。旧的原样 MuScriptor 字节不再直接写盘。
- **检查**：`cargo check --release --lib` 通过；`cargo test --release --lib` 全量 **43 passed; 0 failed**（新增颜色去重/空轨清理测试）。本轮未修改、未构建 Web 端，未做界面截图验证。

### 2027-01-03：调整页布局与试听修复

- **下一步移至顶部**：`render_ai_tab` 只在 `Adjusting` 状态构造 primary `ai-confirm-adjustments` 按钮，并放在标题行 `header_actions` 的「上一步」之后、状态胶囊之前；底部 footer 只保留草稿名/音符数/音轨数。`confirm_ai_adjustments` 改为 `pub(crate)` 供渲染层调用。
- **右侧栏可滚动**：钢琴卷帘右侧的 `sidebar` 增加 `.id("ai-adjustment-sidebar").min_h_0().overflow_y_scroll()`，窗口高度不足时「乐器」与「速度与小节」可纵向滚动，不再被裁切。
- **图二钢琴卷帘缩放与平移**：`AiEditorState` 新增 `zoom_seconds`（默认 16 秒）与 `view_start`；`ai_visible_window` 统一处理跟随播放头居中与手动视窗。`plot` 变为 stateful，`.on_scroll` 根据滚动量指数缩放（向上滚放大、向下滚缩小、锚定鼠标所在时间位置），并在缩放后关闭自动跟随；`Shift+滚轮` / 水平滚动可平移。新增 `on_prepaint` 记录 `ai_roll_bounds`；左键按住拖动按像素差换算时间平移并关闭自动跟随；`on_mouse_up` 结束拖动。顶部提示改为「滚轮缩放 · Shift+滚轮或按住拖动平移」；「跟随播放头」重新开启时以当前缩放保持居中。BPM 改变时同步缩放 `zoom_seconds` / `view_start`，回开头/换拍号/恢复默认时把视窗回到起点。
- **试听模式修复**：发现 Microsoft GS Wavetable Synth 经 `MIDI_MAPPER` 只能同时有一个打开句柄（Python 实测第二次 `midiOutOpen` 返回 4）。AI 调整页之前的独立预览 Engine 在暂停/切页后仍保持 `audition=true`，持续占用 MIDI 输出，导致回到「当前内容」开启「试听模式」时主引擎打不开设备并失败。现在 `release_ai_preview_engine` 在预览暂停、自然结束、修改速度/拍号、确认或切离 AI 页时 `shutdown()` 预览 Engine 并置空（同步 join worker，释放 MIDI 句柄）；若用户此前开着主引擎的试听模式，记录 `ai_preview_restore_audition` 并在释放后自动恢复。主引擎在 AI 预览开始前若 `snapshot.audition` 为真，先 `set_audition_mode(false)`，并通过新增的 `wait_until_audition_device_closed(2s)` 等 worker 真正关闭输出句柄后，再由新预览 Engine 打开试听；旧代码中不释放句柄的 `engine.pause()` 路径已移除。`poll_ai_editor` 自然结束时也走统一释放逻辑。
- **检查**：`cargo check --release --lib` 通过；`cargo test --release --lib` **43 passed; 0 failed**。本轮未构建 Web 端，未进行界面截图实测。

### 2027-01-03：顶部名称、转换页精简与完成页 MIDI 重命名

- **顶部 Tab 改名**：`当前内容` → `本地内容`；`AI相关内容` → `AI音乐转MIDI`；`联网内容` 不变。
- **开始转换页**：移除「重新上传」按钮，只保留主要操作「开始转换」；返回第一步通过顶部「上一步」完成。转换中（`Working` 状态）删除 `LoaderCircle` 圆形加载图标，保留「正在转换 MIDI…」标题、进度条、阶段文字和百分比。
- **完成页重命名 MIDI 文件**：在 `Ready` 页「选择播放列表」旁新增「重命名 MIDI 文件」按钮（`ai-rename-midi`）。复用原有 GPUI Kit 文本对话框和 `dialog_input`，新增 `DialogKind::RenameAiMidi` 与 `open_rename_ai_midi_dialog`。输入预填当前文件主文件名，提示无需输入 `.mid`；`normalize_ai_midi_stem` 去除大小写 `.mid` / `.midi` 后缀并拒绝空名、`.` / `..`、结尾句点及 `\\ / : * ? " < > |` 与控制字符。`rename_ai_midi_file` 校验同名文件冲突后调用 `std::fs::rename`，同步迁移 `midi_cache` 键、所有播放列表中的旧路径、`loaded_path`、`ai_edit.midi_path` 以及 `Ready` 的 `midi_name` / `midi_path`；已加入列表的曲目重命名后仍可载入，确认导出或返回编辑时也使用新路径。重命名失败/重名/非法名称时保留对话框并给出警告 Toast。
- **检查**：新增 `ai_midi_rename_validation_strips_extension_and_rejects_bad_names`；`cargo test --release --lib` 全量 **44 passed; 0 failed**。README 和 reference 的顶部名称、按钮及完成页说明同步；未构建 Web 端，未做界面截图实测。

### 2027-01-03：修复开启过试听模式后 AI 调整页播放失灵

- 用户反馈：先在「本地内容」开启「试听模式」，再生成 MIDI，第三步「修改与调整」的播放按钮没有声音。
- 复现：Rust 探针中，主 Engine 在 `Idle` 形态持有 `audition=true` 的 MIDI 输出；调用 `set_audition_mode(false)` 后仅固定等待 80ms，新预览 Engine 的 `midiOutOpen` 仍报 WinMM 4（设备已在使用中）。等待 800ms 后同一操作成功，说明 `State::audition` 立即变 false 但 worker 实际关闭 `AuditionOutput` 是异步的，固定延时不够。
- 修复：`State` 新增 `audition_device_open`，worker 在 `AuditionOutput::open()` 成功后置 true、drop 时置 false 并 `Condvar::notify_all()`；新增 `Engine::wait_until_audition_device_closed(timeout)` 等真实句柄释放。`refresh_ai_preview_audio` 不再 sleep，调用该方法最多等 2 秒；超时则取消本次播放并恢复主试听。
- 验证：临时 Rust 硬件探针分别覆盖主试听 `Playing` 与 `Idle` 两种状态，`set_audition_mode(false)` + `wait_until_audition_device_closed(2s)` 后，新建预览 Engine 均报告 `audition=true`、`audition_error=None`、`status=Playing`（`--test-threads=1`）；探针不纳入仓库测试。最终永久测试 `cargo test --release --lib` 为 **44 passed; 0 failed**。

### 2027-01-03：精简 AI 状态标签与曲目右键菜单

- **隐藏状态胶囊**：AI 页面顶部右侧在 `Working` 时不再显示「分析中 N%」，在 `Adjusting` 时不再显示「可调整草稿」。`render_ai_tab` 仍保留 `status_pill` 计算，但仅在 Idle / 文件已就绪 / Ready / Failed 时挂到 `header_actions`；转换页和调整页只显示各自需要的内容（进度显示仍在正文及底部状态栏）。
- **曲目列表右键菜单**：给 `render_track_row` 的 row 添加 GPUI Kit `ContextMenuExt::context_menu`，菜单包含「重命名」和 danger「删除」两项。右键任意曲目，选择「重命名」打开 `DialogKind::RenameTrack(usize)` 输入框（复用 `dialog_input`，预填原文件名）；确认调用 `rename_track_file`。选择「删除」调用已有的 `remove_track(index, cx)`（仅从当前播放列表移除，不删磁盘文件），和行尾垃圾桶按钮语义一致。
- **通用重命名路径维护**：把原 `rename_ai_midi_file` 的具体逻辑抽成 `rename_midi_file_by_path(old_path, input, cx)`，供 AI 完成页重命名与列表右键重命名共用：检查目标重名（磁盘 / midi_cache / 所有播放列表），执行 `std::fs::rename`，更新所有播放列表条目、`config.last_file`、`loaded_path`、已载入的 `self.midi.name/path`、`midi_cache` 键、`ai_edit.midi_path` 以及 `Ready` / `Adjusting` 的 MIDI name/path。`normalize_ai_midi_stem` 的去后缀、非法字符与空名校验对两者一致。
- **检查**：`cargo test --release --lib` **44 passed; 0 failed**；本轮未构建 Web 端，未做界面截图实测。

### 2027-01-03：转录结束后释放 MuScriptor Python 内存

- **问题定位**：后台原本在首次转换后常驻到桌面程序退出，`large` 模型会长期占用约 1.17GB（GPU 启动实测更高）。同时 Windows `.venv-muscriptor\Scripts\python.exe` 是 venv 启动器，会再启动真正的 base Python 子进程；实测 `Child::kill()` 只杀掉启动器，真正持有模型的子进程仍在运行。因此即使结束后台也会残留内存。
- **请求级释放**：`ManagedBackend` 新增 `generation` 与 `active_requests`；`ensure_backend` 改为返回 RAII `BackendLease`，复用健康后台时 `active_requests += 1`，启动新后台时 generation 递增且计数为 1。`run` 在请求期间持有 lease；无论成功、失败或取消返回，drop 时调用 `release_backend_generation`，只对匹配的 generation 递减，最后一个活动请求归零即从全局 slot 取出后台并终止。新请求与旧请求重叠时不会误杀新后台。
- **杀整棵进程树**：新增 `terminate_backend_child`：Windows 优先执行隐藏的 `taskkill.exe /PID <pid> /T /F`，随后再 `child.kill()` + `wait()` 兜底；所有旧后台替换、启动超时清理均改用它。实测 `taskkill /T /F` 会同时终止小内存 venv 启动器和约 3.4GB 的真实 Python 子进程；此前手动 `Stop-Process` 启动器后真实 Python 仍残留，已被手工清理。
- **行为变化**：转换完成后后台不再常驻，内存归还；下一次点「开始转换」会重新启动并加载模型（GPU large 预热约数秒，CPU 依机器而定）。Python parent-pid watchdog 仍作为桌面异常退出时的兜底。
- **检查**：`cargo check --release --lib` / `cargo test --release --lib` **44 passed; 0 failed**；未做完整界面转录实测，未构建 Web 端。

### 2027-01-03：联网搜索已下载标记改为精确 MidiShow ID

- **原因**：`online::playlist_file_matches` 对不带数字编号的文件名回退到归一化标题匹配。AI 音频转 MIDI 生成的 `海阔天空.mid` 没有 MidiShow ID，于是同名的所有在线结果（不同作者、不同轨数、不同 ID）都被误判为已下载，按钮变成不可点的「✓ 已下载」，无法下载其它版本。
- **修复**：删除标题回退与 `title_key` / `numeric_bracket_suffix`；现在只匹配文件名末尾的 ` [MidiShow ID]` 后缀（忽略大小写），标题相同但 ID 不同、以及 AI 生成 / 手动导入 / 其它来源的无 ID 同名文件均不再视为在线结果已下载。`find_online_item_location` 与搜索结果按钮都走这一判定，因此这些行会正常显示「下载」；已下载的精确 ID 行仍可点「已下载」跳转载入。
- **测试**：更新 `downloaded_match_requires_exact_midishow_id`：同名不同 ID 不匹配、无编号的 AI / 手动同名文件不匹配、相同 ID 即使改了标题前缀仍匹配。`cargo test --release --lib` **44 passed; 0 failed**。未构建 Web 端，未做界面截图实测。

### 2027-01-03：曲目列表增加绿色「AI转换」来源标签

- **持久化来源**：`AppConfig` 新增 `ai_generated_files: Vec<String>`，配置文件写入 `[AIGenerated] Count / File_i`。`finish_ai_transcription` 在 AI 导出成功并写入 `midishow` 后立即记录生成的绝对路径并保存配置；`rename_midi_file_by_path` 在 AI 完成页重命名或列表右键重命名时同步更新该路径，因此改标题后标签不会丢失。
- **列表标签**：`render_track_row` 在曲名与原有数字编号 Tag 后，对 `ai_generated_files` 命中的路径追加 GPUI Kit `Tag::custom`：浅绿底 `GREEN_DARK`、深绿字 `GREEN`、`Size::Small`、圆角 6px、SEMIBOLD，文字为「AI转换」；绿色标签只在 AI 生成的曲目上显示，联网下载或普通导入的曲目不会因为同名而获得标签。
- **旧版曲目回填**：`backfill_ai_generated_files` 在 `AppView::new` 启动时扫描播放列表与 `last_file`，对未知来源的路径调用 `looks_like_legacy_ai_path`：文件名含 `(AI)`，或 `ai_editor::looks_like_ai_export`（读取文件 → `MidiFile::from_bytes` → `remove_empty_tracks` → 用当前 `encode_adjusted_midi` 重编码后与原始字节完全一致）识别旧版 AI 导出。这样之前手动改成 `花海.mid`、`海阔天空.mid`、`慌啥子嘛.mid` 的 AI 曲目也会标记；导入旧文件时同样补充记录。用现有 midishow 文件做过扫描，正确命中旧 AI 导出且未误标任何下载曲目。
- **检查**：新增 `canonical_ai_export_is_recognized_for_legacy_backfill`（AI 编码可识别，普通 Format 0 MIDI 不会误标），并扩展配置字段往返测试；`cargo test --release --lib` **45 passed; 0 failed**。未构建 Web 端，未做界面截图实测。

### 2027-01-03：新增顶部「设置」Tab

- **页面入口**：`AppTab` 新增 `Settings`；TabBar 在「AI音乐转MIDI」后增加第四个「设置」标签（selected_index 3），右侧标题「常用默认值 · 自动保存到本机配置」，状态栏显示设置提示。`render_root` 接入 `render_settings_tab`，页面采用最大宽度 1000、`settings-scroll` 纵向滚动容器，三张卡片（播放与演奏、AI 音乐转 MIDI 默认值、配置文件与默认值）样式与全站浅色圆角卡片一致。
- **可编辑配置**：新增 `set_play_mode` 保存并提示；默认播放模式用 5 项 segmented ToggleGroup（`PlayMode::ALL`），默认倍速用 0.5/1.0/1.5/2.0× ToggleGroup（复用 `set_speed_preset`），和弦分解 Toggle 复用 `toggle_decompose`，延迟补偿 −10/+10/清零复用 `adjust_latency`，目标音域最低/最高 −/+ 复用 `adjust_pitch_min` / `adjust_pitch_max`（立即 `engine.set_options`）。AI 默认设备/模型用独立 id 的 CPU/GPU 与 small/medium/large ToggleGroup，调用既有 `set_ai_device` / `set_ai_model_size`。所有修改即时写入配置。
- **配置管理**：显示 `config_store.path` 并可「打开配置文件夹」（复用 `open_config_folder`）。新增 `reset_settings_to_defaults`：重置播放模式、和弦分解、倍速、延迟补偿、音域、AI 设备/模型为 `AppConfig::default()`，同步 `engine.set_options` / `engine.set_speed` / `speed_slider` / `speed_input` / `latency_input` 后保存并 Toast；播放列表、键位、窗口尺寸、MIDI 文件与 AI 生成来源标记保持不变。
- **检查**：`cargo check --release --lib` 通过；`cargo test --release --lib` **45 passed; 0 failed**。未构建 Web 端，未做界面截图实测。

### 2027-01-03：联网下载失败改用 GPUI Kit AlertDialog

- **取消右上角 Alert**：删除 `AppView::download_alert` 状态、`render_download_alert`、根视图末尾的 Alert 覆盖层及 `Alert` 导入，不再使用右上角红色 `Alert::error` 或自动清除逻辑。
- **AlertDialog 模态提示**：native `show_download_error(window, cx, detail)` 在保留底部状态 Toast（`下载失败：{detail}`）的同时调用 `window.open_alert_dialog(cx, ...)`。对话框主标题为「下载错误」，副标题（description）直接使用原始错误原因（如站点积分/额度不足、网络错误、服务返回失败或 MIDI 解析失败），不重复加「下载失败：」前缀；只有一个 `ok_text("知道了")` 主操作按钮（Primary 黑底白字），`on_ok` 返回 true 关闭；默认模态遮罩、无取消按钮、无右上角关闭，按 Enter 也可确认。
- **调用链**：`poll_runtime(window, cx)` 把 `window` 传入 `poll_online(window, cx)`；native `online::download` 的 `Err(error)` 与下载线程 channel `Disconnected` 走 `show_download_error(window, cx, detail)`。Web 的异步 download 错误分支因无 Window 参数仅保留 `show_download_error(detail, cx)` 的 Toast 回退（Web 端未构建/未修改）。搜索失败仍使用原搜索结果内联错误。
- **检查**：`cargo check --release --lib` 通过；`cargo test --release --lib` **45 passed; 0 failed**。未做界面截图实测，未构建 Web 端。

### 2027-01-03：下载错误对话框居中与和弦分解按钮样式修正

- **AlertDialog 居中**：`show_download_error` 的 `open_alert_dialog` builder 在 `.title("下载错误").description(...)` 后增加 `.centered()`，让 AlertDialog 在窗口水平与垂直方向都居中，而不是默认距顶部约窗口高度十分之一的位置；其余模态遮罩与「知道了」行为不变。
- **和弦分解按钮**：设置页「播放与演奏」里的和弦分解不再使用带 `.flex_1()` 的 `ai_option_toggle`/`Toggle`（之前会拉成长条白色切换控件），改为与「清零」完全同款的 GPUI Kit 默认 `Button::new("settings-decompose").with_size(Size::Medium).shadow_xs()`（白底、浅灰圆角边框、深色居中文字）。按钮文案按状态在「开启和弦分解」/「关闭和弦分解」间切换，点击取反并调用 `toggle_decompose`；旁边说明显示「当前已开启/已关闭」。
- **检查**：`cargo test --release --lib` **45 passed; 0 failed**。未做界面截图实测，未构建 Web 端。

### 2027-01-03：顶部 Tab 更名为「音频转MIDI」与「全局设置」

- `render_tab_bar` 的第 3 个 Tab 文案由「AI音乐转MIDI」改为「音频转MIDI」，第 4 个 Tab 与 `render_settings_tab` 页面标题由「设置」改为「全局设置」；AppTab 枚举与索引行为不变，README / reference 当前可见标签同步。
- `cargo test --release --lib` **45 passed; 0 failed**；未做界面截图实测，未构建 Web 端。

### 2027-01-03：全局设置新增「转换完成后保留 MuScriptor 后台内存」Checkbox

- **配置**：`AppConfig` 新增 `ai_keep_backend_in_memory: bool`（默认 `false`），`[General] AIKeepBackend=0|1` 解析/序列化并纳入配置往返测试；旧配置缺省为关闭。`AppView::new` 据此调用 `ai_native::set_keep_backend_resident(...)` 初始化运行时开关。设置页「AI 音乐转 MIDI 默认值」新增 GPUI Kit `Checkbox::new("settings-ai-keep-backend").with_size(Size::Medium).checked(...).label("转换完成后保留 MuScriptor 后台内存")`，受控 `on_click(&bool)` 调用新 `set_ai_keep_backend_in_memory` 即时保存并 Toast；说明文字随状态显示开启/关闭及下次转换复用/自动释放的差异。
- **后台行为**：`ai_native` 新增全局 `KEEP_BACKEND_RESIDENT: AtomicBool`、`set_keep_backend_resident`、`release_idle_backend`。`release_backend_generation` 在最后一个活动请求归零时检查开关：关闭则原逻辑 `slot.take()` 并杀整棵进程树；开启则只把 `active_requests` 减到 0，保留 slot、generation 与已加载模型的 Python 进程，下次同模型/设备且 `/health` 正常的转换直接复用、不再重新加载。取消勾选立即调用 `set_keep_backend_resident(false)` → `release_idle_backend()` 清理空闲后台；若转换仍在进行，仅当最后一个请求结束且开关为关闭时释放。切换模型/设备仍会终止旧后台；重置默认设置也会关闭开关并释放空闲后台；退出 app 仍有 Python parent-pid watchdog。
- **检查**：`cargo test --release --lib` **45 passed; 0 failed**；未做界面截图实测，未构建 Web 端。
