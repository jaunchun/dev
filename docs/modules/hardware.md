# hardware

`src/llm/hardware.rs`. GPU memory for the fit rules: `hardware.vram_gb` from the config if set, otherwise the largest value from `nvidia-smi --query-gpu=memory.total`, otherwise unknown (local-model size warnings are then skipped). AMD, Intel and Apple GPUs are not detected yet; set `vram_gb` by hand there.
