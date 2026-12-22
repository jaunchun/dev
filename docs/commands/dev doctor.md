# dev doctor

Checks, then prints one line each:

- the config file and theme;
- the **system** (OS and package manager) and, if the terminal cannot draw Unicode, a note that plain ASCII symbols are in use ([[platform]]);
- the terminal (interactive? size, colour);
- tools: `git` (required); `gh`, `glab`, `docker`, `pil`, `nvidia-smi` (optional). **A missing tool shows the install command for your distribution**: `not found; install with: sudo pacman -S github-cli`;
- the editor, GPU memory (NVIDIA, or AMD on Linux), where API keys are stored ([[keys]]);
- every provider (model count or the reason it is not ready) and the default model.

Run it first on a new machine and whenever a model call fails. It always re-queries providers (bypasses the cache). File: `src/commands/doctor.rs`. See [[Linux Notes]].
