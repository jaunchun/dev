# hardware

`src/llm/hardware.rs`. GPU memory for the fit rules: `hardware.vram_gb` from the config if set; otherwise on Linux the largest AMD card from `/sys/class/drm/card*/device/mem_info_vram_total` (bytes, no tools needed); otherwise the largest value from `nvidia-smi --query-gpu=memory.total`; with both an AMD iGPU and an NVIDIA card the bigger number wins. Unknown means local-model size warnings are skipped. Intel and Apple GPUs are not detected; set `dev config set hardware.vram_gb 12` there. Tested with fake sysfs folders (`amdgpu_vram_in`).
