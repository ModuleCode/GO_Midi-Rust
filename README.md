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
| AI 音乐转 MIDI | Windows 与 Web 版均可使用：在「AI相关内容」页通过 GPUI Kit Stepper 分四步完成「上传文件」→「开始转换」→「修改与调整」→「选择保存到的列表」。识别后端为开源 [MuScriptor](https://github.com/muscriptor/muscriptor)，通过本机 Python/PyTorch 服务生成可能包含多个乐器音轨的 MIDI（需先启动后台并接受模型许可）；第三步提供钢琴卷帘、可听预览、音轨 S 独奏 / 静音、悬停高亮与速度、拍号调整，确认后 Windows 版保存到运行目录下的 `midishow` 文件夹。 |
| 现代界面 | GPUI Kit 组件与浅色主题，顶部包含「当前内容」「联网内容」「AI相关内容」三个 Tab。 |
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

## Web 版

Web 版与桌面版共用 GPUI Kit 界面、主题和大部分状态逻辑，在浏览器中通过 `<canvas>` 渲染。当前支持本地 MIDI 导入与真实播放进度、WebAudio 试听、MidiShow 在线搜索 / 下载，以及「AI相关内容」页的音频转 MIDI。

AI 转 MIDI 的识别后端是开源项目 [MuScriptor](https://github.com/muscriptor/muscriptor)（Kyutai × Mirelo）。桌面版与 Web 版都把音频发送到本机 `http://127.0.0.1:8222` 的 MuScriptor 服务，通过上游 `/transcribe` 的 SSE 事件流取得进度，并接收它生成的 MIDI。模型不在 Rust 或 WebAssembly 中运行，也不会把音频发送到外网。

首次使用需安装 Python 依赖，确认并接受 Hugging Face 上的 MuScriptor 模型许可（模型权重为 **CC BY-NC 4.0，仅限非商业用途**；代码为 MIT），设置 `HF_TOKEN` 后启动后台：

```powershell
$env:HF_TOKEN = "hf_..."
.\scripts\start-muscriptor.ps1 -Model small
```

脚本会创建 `.venv-muscriptor` 并安装 CPU PyTorch 与 `muscriptor==0.4.0`；完整步骤与模型选项见 [MuScriptor 后端说明](backend/README.md)。

选择音频后点击「开始转换」显示识别进度，完成后进入「修改与调整」钢琴卷帘界面（可按音轨查看音符，调节固定速度、拍号），确认后在第四步从播放列表菜单选择目标列表。MuScriptor 是多乐器模型，输出可能包含多个乐器音轨，不再强制拆成两轨。第 2–4 步右上角都有「上一步」按钮：可退回修改节奏、重新转换或重新上传；转换中返回会中止当前 HTTP 请求并忽略结果，Web 的下一次同客户端请求会让 MuScriptor 提前停止上一任务。生成结果为实验性转录，可能包含识别误差。浏览器无法枚举 Windows 窗口、注入游戏按键、注册全局 F12 或进行 NTP 校时；键位文件导入导出仍不可用。导入、下载和 AI 生成的曲目及设置仅保存在页面内存中，刷新后清空。

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.132 --locked
powershell -ExecutionPolicy Bypass -File scripts/build-web.ps1

# 在仓库的上一级目录执行
python -m http.server 4173 --bind 127.0.0.1 --protocol HTTP/1.1 --directory dist/web
```

更多说明见 [Web 版文档](web/README.md)。

## 构建

要求 Rust 1.101+（Edition 2024）、Visual Studio 2022 Build Tools（MSVC + Windows SDK）和 CMake。

```powershell
cargo test                    # 42 项单元测试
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
