"""Local MuScriptor HTTP bridge for GO_MIDI!.

The upstream project (https://github.com/muscriptor/muscriptor) ships a
FastAPI server.  GO_MIDI! only adds permissive CORS so the browser build can
reach the localhost-only service; all model inference still comes directly
from MuScriptor's ``TranscriptionModel`` and ``create_app``.
"""

from __future__ import annotations

import argparse
import logging


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run the local MuScriptor backend used by GO_MIDI!",
    )
    parser.add_argument("--host", default="127.0.0.1", help="bind address")
    parser.add_argument("--port", type=int, default=8222, help="HTTP port")
    parser.add_argument(
        "--model",
        default="small",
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
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    logging.basicConfig(level=logging.INFO, format="%(levelname)s %(name)s: %(message)s")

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
