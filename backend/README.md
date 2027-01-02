# MuScriptor backend

GO_MIDI! 的 AI 转 MIDI 使用开源 [MuScriptor](https://github.com/muscriptor/muscriptor)（Kyutai × Mirelo）。
MuScriptor 是 Python/PyTorch 模型，不能直接链接进 Rust 二进制，所以它的源代码已放在
`third_party/muscriptor/`（upstream commit `2d8f328`，PyPI 0.4.0），Rust 桌面程序会在第一次点「开始转换」时自动在后台启动它。

默认模型为 **`large`**。模型权重 **不随仓库分发**。

## 一键启动流程

1. **接受模型许可**：打开 <https://huggingface.co/MuScriptor/muscriptor-large>，登录并接受 **CC BY-NC 4.0**（仅非商业用途）许可。
2. **准备 Hugging Face token**：在 <https://huggingface.co/settings/tokens> 创建 read token。
3. **准备 Python 环境（只需一次）**：

   ```powershell
   cd D:\Workspace\DeepseekDSTP\GoMIDIRUST\GO_Midi-Rust
   .\scripts\start-muscriptor.ps1 -SetupOnly
   ```

   脚本默认在仓库根目录创建 `.venv-muscriptor`，安装 CPU `torch` / `torchaudio` 和 `third_party/muscriptor`。
   本机已经装好，可跳过。需要 CUDA 时加 `-TorchIndexUrl https://download.pytorch.org/whl/cu128`（对应可用的 PyTorch 源）。

4. **提供 token**（三选一）：
   - 在仓库根目录或 `dist` 目录新建 `.env` 文件（已加入 `.gitignore`），内容为：

     ```dotenv
     HF_TOKEN=hf_xxxxxxxx
     ```

   - 或在启动桌面 exe 前设置环境变量：`$env:HF_TOKEN = 'hf_xxxxxxxx'`；
   - 或者先把 Hugging Face token 配置为当前用户的环境变量。

5. 打开 GO_MIDI!，选择音频并点击 **「开始转换」**。无需先手动运行服务或打开终端：
   - Rust 在 `go-midi-ai` 工作线程中找到 `backend/muscriptor_server.py` 和 `.venv-muscriptor` 的 Python；
   - 以隐藏窗口启动 `muscriptor_server.py --model large --parent-pid <桌面进程PID>`；它先加载/首次下载 `muscriptor-large` 权重，再开始监听本机端口；
   - 等 `/health` 就绪后，Rust 用 multipart 上传音频到 `/transcribe`，按 MuScriptor SSE 的 `completed/total` 更新进度，并把 `transcription_complete` 的 MIDI 交给现有「修改与调整」界面；
   - 后台进程退出与桌面 exe 生命周期绑定：桌面进程关闭后，Python watchdog 会结束服务；
   - 再次转换会复用同一后台和已加载的模型。

   日志写到 `%TEMP%\go-midi-muscriptor-backend.log`。首次下载 large 权重（约 5.5 GB）可能较慢；出现连接/启动失败时错误提示会附带日志尾部。

## 环境变量

| 变量 | 用途 |
| --- | --- |
| `HF_TOKEN` | Hugging Face token；也可通过 `.env` 提供，参见上面的路径。 |
| `GO_MIDI_MUSCRIPTOR_MODEL` | 临时覆盖自动启动的模型，默认且推荐 **`large`**；仅用于调试，不要用来绕过 large 要求。 |
| `GO_MIDI_MUSCRIPTOR_DEVICE` | 传给 MuScriptor 的 `--device`，例如 `cuda`、`cuda:0`、`cpu`。 |
| `GO_MIDI_MUSCRIPTOR_DTYPE` | 传给 MuScriptor 的 `--dtype`，例如显存较紧时用 `float16`；默认由 MuScriptor 自动选择。 |
| `GO_MIDI_MUSCRIPTOR_PYTHON` | 覆盖自动查找的 Python 解释器路径。 |
| `GO_MIDI_MUSCRIPTOR_ROOT` | 覆盖查找 `backend/` 源码和虚拟环境的根目录。 |
| `GO_MIDI_MUSCRIPTOR_PORT` | 覆盖自动选择的本机端口（默认先尝试 8222，占用时自动取空闲端口）。 |
| `GO_MIDI_MUSCRIPTOR_URL` | 若显式指定，则**不自动启动**后台，只把请求发往该地址（高级调试用）。 |

`large`（1.4B 参数）权重约 5.5 GB，使用 GPU 时需要足够显存；GTX 1650 4GB 可在 `GO_MIDI_MUSCRIPTOR_DTYPE=float16` 下尝试，显存不足时 MuScriptor 会报错并写入后台日志。CPU 可以运行，但会明显更慢。模型与 `torch` 的实现版本由 upstream 决定。

## 手动运行（仅排查）

```powershell
$env:HF_TOKEN = "hf_..."
.\scripts\start-muscriptor.ps1 -Model large -Device auto -DType auto
```

不传 `-DType` 时用 upstream 自动选择。也可以直接运行：

```powershell
.\.venv-muscriptor\Scripts\python.exe .\backend\muscriptor_server.py --model large --port 8222
```

如果使用 `GO_MIDI_MUSCRIPTOR_URL` 指向手动服务，桌面程序不会自动启动后台。正常使用时不需要这一步。

## 许可

- MuScriptor **代码**：MIT（`third_party/muscriptor/LICENSE`）。
- MuScriptor **模型权重**：Hugging Face gated 的 **CC BY-NC 4.0**，仅限非商业用途，需要你本人接受许可并遵守其条款；GO_MIDI! 不附带权重、不绕过许可。
