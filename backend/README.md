# MuScriptor backend

GO_MIDI!'s AI transcription uses the open-source
[MuScriptor](https://github.com/muscriptor/muscriptor) repository by Kyutai and
Mirelo. The Rust application and the browser UI no longer run Basic Pitch:
both send audio to a localhost MuScriptor service and receive its MIDI through
the upstream `/transcribe` SSE endpoint (with `/transcribe/midi` also
available).

## One-time model setup

MuScriptor's **code** is MIT-licensed. Its **model weights** are gated on
Hugging Face under **CC BY-NC 4.0** (non-commercial). You must accept the
model license yourself and authenticate on this machine before first use.

1. Open the model page and accept the license:
   <https://huggingface.co/MuScriptor/muscriptor-small> (or `-medium`, `-large`).
2. Create a read token at <https://huggingface.co/settings/tokens>.
3. In a terminal, set `HF_TOKEN` to that token and run:

   ```powershell
   $env:HF_TOKEN = "hf_..."
   .\scripts\start-muscriptor.ps1
   ```

`start-muscriptor.ps1` creates `.venv-muscriptor`, installs CPU PyTorch and
`muscriptor==0.4.0` on first run, then starts the local service at
`http://127.0.0.1:8222`. Its first transcription downloads the selected
weights and caches them locally.

Optional arguments: `-Model small|medium|large`, `-Device auto|cpu|cuda`,
`-Port 8222`, `-TorchIndexUrl <PyTorch wheel index>`. The script installs
`torch` and `torchaudio` from the selected index (CPU by default; pass the
matching CUDA index for GPU wheels). On a machine without a usable GPU use
`small` (the script's default); `medium` is MuScriptor's own
accuracy-oriented default.

## Manual start

```powershell
.\.venv-muscriptor\Scripts\python.exe .\backend\muscriptor_server.py --model small --port 8222
```

Or with `uv`: `uvx --from muscriptor==0.4.0 muscriptor serve --port 8222`, but
that upstream command has no CORS headers. Use the bridge script when running
the browser build directly from `http://127.0.0.1:4173`; the desktop build only
needs the HTTP API and works with either.

The default base URL is `http://127.0.0.1:8222`. Override it with
`GO_MIDI_MUSCRIPTOR_URL` for the desktop process, or set
`globalThis.__GO_MIDI_MUSCRIPTOR_URL` before `main.js` loads for the browser.
