"""Local MuScriptor HTTP bridge for the GO_MIDI! desktop app.

The upstream project (https://github.com/muscriptor/muscriptor) ships a
FastAPI server. The desktop app starts this bridge as a private background
process on demand. All model inference still comes directly from the
vendored MuScriptor ``TranscriptionModel`` and ``create_app``.
"""

from __future__ import annotations

import argparse
import logging
import os
import sys
import threading
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
VENDORED_MUSCRIPTOR = ROOT / "third_party" / "muscriptor"


def _load_local_env() -> None:
    """Load a local .env so double-clicking the desktop exe can use HF_TOKEN."""
    for path in (
        ROOT / ".env",
        ROOT.parent / ".env",
        ROOT.parent / "GO_Midi-Rust" / ".env",
        Path.cwd() / ".env",
    ):
        if not path.is_file():
            continue
        try:
            lines = path.read_text(encoding="utf-8-sig").splitlines()
        except OSError:
            continue
        for line in lines:
            line = line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key = key.strip()
            value = value.strip().strip('"').strip("'")
            if key and key not in os.environ:
                os.environ[key] = value


def _watch_parent(parent_pid: int) -> None:
    """Exit the backend when the desktop process that spawned it goes away."""
    if os.name == "nt":
        import ctypes

        kernel32 = ctypes.windll.kernel32
        handle = kernel32.OpenProcess(0x00100000, False, parent_pid)  # SYNCHRONIZE
        if not handle:
            return

        def wait_for_parent() -> None:
            kernel32.WaitForSingleObject(handle, 0xFFFFFFFF)
            os._exit(0)

        threading.Thread(
            target=wait_for_parent, name="go-midi-parent-watch", daemon=True
        ).start()
    else:

        def poll_parent() -> None:
            while os.getppid() == parent_pid:
                time.sleep(1)
            os._exit(0)

        threading.Thread(
            target=poll_parent, name="go-midi-parent-watch", daemon=True
        ).start()


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run the local MuScriptor backend used by GO_MIDI!",
    )
    parser.add_argument("--host", default="127.0.0.1", help="bind address")
    parser.add_argument("--port", type=int, default=8222, help="HTTP port")
    parser.add_argument(
        "--model",
        default="large",
        help="model size (small, medium, large), a local .safetensors path, or an HF/HTTP source",
    )
    parser.add_argument(
        "--device",
        default="auto",
        help="torch device: auto, cpu, cuda, cuda:0, mps, ...",
    )
    parser.add_argument(
        "--dtype",
        default=None,
        help="transformer dtype: float32, float16, or bfloat16 (default: automatic)",
    )
    parser.add_argument(
        "--allow-origin",
        default="*",
        help="CORS allow-origin value for the browser build (default: *)",
    )
    parser.add_argument(
        "--parent-pid",
        type=int,
        default=None,
        help="exit when this parent process disappears (used by GO_MIDI! desktop)",
    )
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    _load_local_env()
    if args.parent_pid:
        _watch_parent(args.parent_pid)
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")

    if VENDORED_MUSCRIPTOR.is_dir():
        sys.path.insert(0, str(VENDORED_MUSCRIPTOR))

    import uvicorn
    from muscriptor.server import create_app
    from muscriptor.transcription_model import TranscriptionModel
    from starlette.middleware.cors import CORSMiddleware

    device = None if args.device == "auto" else args.device
    print(f"Loading MuScriptor ({args.model})…", flush=True)
    model = TranscriptionModel.load_model(
        weights_path=args.model,
        device=device,
        dtype=args.dtype,
    )
    app = create_app(model)
    @app.get("/go-midi/info")
    async def go_midi_info():
        return {
            "service": "go-midi-muscriptor",
            "model": args.model,
            "device": args.device,
            "dtype": args.dtype,
        }

    app.add_middleware(
        CORSMiddleware,
        allow_origins=[args.allow_origin],
        allow_credentials=False,
        allow_methods=["GET", "POST", "OPTIONS"],
        allow_headers=["*"],
    )
    print(
        f"MuScriptor backend ready at http://{args.host}:{args.port} "
        f"(POST /transcribe → SSE, POST /transcribe/midi, GET /health)",
        flush=True,
    )
    uvicorn.run(app, host=args.host, port=args.port, log_level="info")


if __name__ == "__main__":
    main()
