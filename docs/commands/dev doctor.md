# dev doctor

Checks, then prints one line each: config file, theme, terminal (interactive? size, colour), tools (`git` required; `gh`, `glab`, `docker`, `pil`, `nvidia-smi` optional), editor, GPU memory, keychain support, every provider (model count or the reason it is not ready), and the default model. Run it first on a new machine and whenever a model call fails. It always re-queries providers (bypasses the cache). File: `src/commands/doctor.rs`.
