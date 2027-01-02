<p align="center">
  <img src="docs/preview.png" alt="GO_MIDI! · Rust Studio" width="100%" />
</p>

<div align="center">

# GO_MIDI! · Rust Studio

MIDI to Game Keys // 游戏自动演奏

[![Version](https://img.shields.io/badge/version-2.0.0-111827)](Cargo.toml)
[![License](https://img.shields.io/github/license/ModuleCode/GO_Midi-Rust?label=license)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2024-EA4800?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![GPUI Kit](https://img.shields.io/badge/UI-GPUI%20Kit-111827)](https://github.com/longbridge/gpui-kit)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20WebAssembly-0078D4?logo=windows&logoColor=white)](#web-版)
[![GitHub stars](https://img.shields.io/github/stars/ModuleCode/GO_Midi-Rust?style=social)](https://github.com/ModuleCode/GO_Midi-Rust/stargazers)
[![Discord](https://img.shields.io/badge/Discord-Join%20Community-5865F2?logo=discord&logoColor=white)](https://discord.gg/A3Q68VNbF)

[快速开始](#快速开始) · [功能特性](#功能特性) · [Web 版](#web-版) · [构建](#构建) · [详细说明](docs/reference.md) · [更新记录](docs/changelog.md)

</div>

## 项目简介

GO_MIDI! 是面向 Windows 游戏自动演奏的 MIDI 工具。导入 `.mid` / `.midi` 文件后，它会把音符按游戏键位映射成键盘、鼠标输入并发送到目标窗口，适用于《燕云十六声》等支持自定义键位的游戏。

本项目是 [GO_Midi](https://github.com/qr-rp/GO_Midi)（C++17 + wxWidgets）的 **Rust + GPUI Kit** 重构版。桌面界面采用浅色中性主题与 GPUI Kit 组件，同时提供同一套界面的 WebAssembly 网页版。

## 功能特性

| 模块 | 说明 |
| --- | --- |
| 自动演奏 | 读取 Format 0 / 1 MIDI、变速与拍号；按游戏键位发送键盘、鼠标输入，支持目标窗口 `PostMessage` 和前台 `SendInput`。 |
| 多通道与智能移调 | 可播放音轨数 + 1 个动态通道；每个通道可独立启用、绑定窗口、音轨与半音移调，支持智能八度与和弦分解。 |
| 键位方案 | 内置 FF14 与《燕云十六声》两套预设，支持自定义映射的导入、导出与编辑，兼容多种文本编码。 |
| 播放控制 | 播放 / 暂停 / 停止 / 进度跳转、4 档倍速、5 种播放模式、AB 循环、自然结束与列表续播。 |
| 联网内容 | 搜索并下载 MidiShow 曲库，可指定目标播放列表；已下载曲目带独立标记并可跳转载入。 |
| 试听与定时 | Windows 内置 MIDI 合成器试听；NTP 校时、定时播放与延迟补偿；Web 版试听改用 WebAudio。 |
| AI 音乐转 MIDI | Windows 桌面版使用 vendored 的 [MuScriptor](https://github.com/muscriptor/muscriptor) `large` 模型：在「音频转MIDI」页分四步「上传文件」→「开始转换」→「修改与调整」→「选择保存到的列表」，第一次点「开始转换」时 Rust 自动在后台启动 MuScriptor Python 进程。第二步可选择 CPU/GPU 与 small/medium/large；第三步提供钢琴卷帘（每个乐器使用互不重复的颜色）、可听预览、音轨 S 独奏 / 静音、悬停高亮与速度、拍号调整；0 音符的音轨会被移除。确认后保存到运行目录下的 `midishow` 文件夹；加入曲目列表后显示绿色「AI转换」标签，重命名或重启后仍保留。首次需要接受模型许可并配置 `HF_TOKEN`。 |
| 现代界面 | GPUI Kit 组件与浅色主题，顶部包含「本地内容」「联网内容」「音频转MIDI」「全局设置」四个 Tab；全局设置页可管理播放与 AI 默认值（含 Checkbox「转换完成后保留 MuScriptor 后台内存」）并立即保存。 |
| Web 版 | 同一套界面编译为 WebAssembly，支持本地 MIDI 导入、真实播放进度、WebAudio 试听、在线搜索与下载、AI 音乐转 MIDI。 |

更完整的界面说明、键位格式、配置项和迁移说明见 [详细说明](docs/reference.md)。

## 快速开始

1. 运行 `GO_Midi-Rust.exe`。发布版会请求管理员权限（UAC），用于向游戏窗口发送按键。
2. 点击「导入文件」，选择 `.mid` / `.midi` 文件。
3. 点击「加载键位」→ 选择「燕云十六声」，目标音域会自动调整为 `48–83`。
4. 点击底部的「打开通道」，在「通道1」选择游戏窗口。未选择窗口时会用 `SendInput` 发送到前台窗口；指定窗口后改用 `PostMessage`，不会抢走游戏焦点。
5. 点击「播放」，或按全局 `F12` 暂停 / 继续。若游戏以管理员身份运行，本程序也需要管理员权限。

> [!TIP]
> 只想先试听效果时，不需要设置游戏窗口：选中曲目 → 点击「试听模式」→「播放」，即可通过内置 MIDI 合成器试听，不向任何游戏发送按键。想从曲库找歌，切换到「联网内容」搜索并下载。

## AI 转 MIDI：MuScriptor large 自动后台

MuScriptor（Kyutai × Mirelo，[上游仓库](https://github.com/muscriptor/muscriptor)）的 Python 源码已经固定在
`third_party/muscriptor/`（commit `2d8f328`，代码 MIT）。Rust 桌面版不再使用 Basic Pitch，也不要求你先手动运行 HTTP 服务：

- 在「音频转MIDI」选择音频并点击 **「开始转换」** 后，`go-midi-ai` 后台线程找到仓库内的 `backend/muscriptor_server.py` 和 `.venv-muscriptor` 的 Python，自动以隐藏进程启动 MuScriptor large（默认端口 8222，占用时选空闲端口）。
- 后台加载模型完成后，Rust 通过 `/health` 检查，然后用 multipart 上传音频到 `/transcribe`；`progress` SSE 的 `completed/total` 更新进度条，`transcription_complete` 里的 MIDI 进入「修改与调整」。
- 后台按转换请求租用：默认在一次转录成功、失败或取消后，最后一个活动请求结束就终止整个 Python 进程树并释放模型内存；下一次转换会按需重新启动并加载模型。可在「全局设置 → AI 音乐转 MIDI 默认值」勾选 `Checkbox`「转换完成后保留 MuScriptor 后台内存」（配置键 `AIKeepBackend`，默认关闭）；勾选后转换结束保留常驻 Python 进程，下次转换复用已加载模型，取消勾选会立即释放空闲后台（仍处于转换中的会在本次完成后释放）。Windows 的 `.venv-muscriptor\Scripts\python.exe` 只是启动器，实际解释器是它的子进程，因此用进程树终止而不是只杀启动器。桌面程序意外退出时仍由 Python 端的 parent-pid watchdog 兜底。启动日志位于 `%TEMP%\go-midi-muscriptor-backend.log`。

首次准备仅需完成下面的模型许可与 token：

1. 打开 <https://huggingface.co/MuScriptor/muscriptor-large> 登录并接受 **CC BY-NC 4.0**（仅非商业用途）模型许可。
2. 在 <https://huggingface.co/settings/tokens> 创建 read token。
3. 在仓库根目录（或 `dist`）创建 `.env` 文件：`HF_TOKEN=hf_...`，或给桌面进程设置同名环境变量；详细路径和可选参数见 [MuScriptor 后端说明](backend/README.md)。
4. 若在新机器上：运行 `.\scripts\start-muscriptor.ps1 -SetupOnly` 创建 `.venv-muscriptor`、安装 CPU PyTorch 与 vendored MuScriptor 源码（本机已完成）。

模型权重不随仓库分发，`large` 约 5.5 GB，首次推理会自动下载到 Hugging Face 缓存。第二步提供两排 Toggle 分段选项：**运行设备 `CPU / GPU`**、**模型大小 `small / medium / large`**，默认 `CPU / large`，选择会保存到配置。GPU 选择需要 CUDA 版 PyTorch，Rust 会自动以 `--device cuda --dtype float16` 启动后台；切换设备或模型后，下次「开始转换」会自动重启后台。GTX 1650 4GB 尝试 large + float16 仍可能显存不足，可在界面直接切到 medium / small 或 CPU。

识别完成后进入「修改与调整」：钢琴卷帘按 MuScriptor 返回的乐器音轨着色，支持试听、S 独奏、静音、悬停淡化、速度和拍号调整。第 2–4 步右上角有「上一步」可退回；回退时停止试听，转换中返回则中止当前请求并忽略结果。生成结果为实验性转录，可能包含识别误差。

Web 端已停止维护；本仓库当前只以 Windows 桌面版为交付目标。

## 构建

要求 Rust 1.101+（Edition 2024）、Visual Studio 2022 Build Tools（MSVC + Windows SDK）和 CMake。

```powershell
cargo test                    # 45 项单元测试
cargo run                     # 开发运行
cargo build --release         # 发布构建：target\release\GO_Midi-Rust.exe
python scripts/generate_samples.py
```

示例文件为项目原创的 `samples/星河练习曲.mid`（多轨、变速）与 `samples/晨光即兴曲.mid`（单轨）。

## 配置

配置文件默认位于可执行文件同目录的 `config.ini`，自定义键位位于 `keymaps/`。也可以直接打开 MIDI 文件：

```powershell
GO_Midi-Rust.exe "D:\Music\曲子.mid"
```

| 环境变量 | 作用 |
| --- | --- |
| `GO_MIDI_CONFIG_DIR` | 使用指定目录读写配置与键位 |
| `GO_MIDI_DISABLE_INPUT=1` | 完整运行引擎但不注入键盘，用于安全验证 |
| `GO_MIDI_NO_ELEVATE=1` | 跳过发布版的启动 UAC 提权 |

## 文档与验证

- [使用与开发参考](docs/reference.md)：界面说明、完整功能清单、配置、构建与项目结构
- [Web 版文档](web/README.md)：WebAssembly 构建、使用与能力边界
- [验证记录](docs/verification.md)：工具链版本、测试与实机验证、Release 校验值
- [更新记录](docs/changelog.md)：完整迭代历史

## 许可证

MIT。原项目版权：Copyright (c) 2026 qr-rp；详见 [LICENSE](LICENSE)。本项目保留同一 MIT 许可证，并注明基于 GO_Midi 重构。
