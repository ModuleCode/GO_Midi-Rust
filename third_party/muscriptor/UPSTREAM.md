# Vendored MuScriptor source

- Upstream: <https://github.com/muscriptor/muscriptor>
- Revision: `2d8f3289cd65b743fb2aee9ce78131214a744ca4` (PyPI version 0.4.0)
- Vendored paths: `muscriptor/`, `LICENSE`, `pyproject.toml`, `README.md`
- Local modifications: none. GO_MIDI!'s bridge lives outside this directory in
  `backend/muscriptor_server.py`.

The upstream code is licensed under the MIT License (see `LICENSE`). The model
weights downloaded by MuScriptor are separate Hugging Face gated artifacts
under CC BY-NC 4.0. GO_MIDI! does not bundle weights and does not bypass the
license gate.
