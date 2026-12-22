# Linux notes (Arch first)

dev is developed on Linux; v0.2.0 adds the pieces that differ between distributions. Tested here on Ubuntu with the whole test-suite; the Arch-specific files (`PKGBUILD`, pacman hints) were written from the Arch conventions but **not run on an Arch machine**, so treat them as a good first draft.

## Install

```
./install.sh                    # builds and installs into ~/.local (no sudo), with bash/zsh/fish completions
sudo ./install.sh --prefix /usr/local
./install.sh --uninstall
```

On Arch you need `rust` (or `rustup`), `base-devel` (a C compiler: the Lua themes are compiled in) and `git`:

```
sudo pacman -S --needed rust base-devel git
```

A package: `cd packaging/arch && makepkg -si` builds from your checkout (no download). Optional packages are listed in the `optdepends`: `github-cli`, `glab`, `docker`, `nvidia-utils`, `ollama`, `python-build`, `python-twine`.

zsh: add `fpath=(~/.local/share/zsh/site-functions $fpath)` before `compinit` when installing into `~/.local`.

## Where things live

| What | Default | With XDG |
|---|---|---|
| config | `~/.devrc.toml` | `$XDG_CONFIG_HOME/dev/config.toml` |
| data (themes, presets, caches, keys) | `~/.dev/` | `$XDG_DATA_HOME/dev/` |

The classic locations always win when they exist, so nobody's settings move. The XDG ones are used when the variable is set, or when that file or folder already exists. `dev config path` and `dev template path` print the real ones. (Code: `resolve_paths` in [[config]].)

## API keys

The Linux keychain backend that works on every machine (the kernel keyring) forgets keys at reboot, and the Secret Service (GNOME Keyring, KWallet, KeePassXC) is not on every machine. So on Linux `dev key set` writes `~/.dev/keys.toml`, readable only by you (mode 600), the same approach as `gh` and `aws`. Environment variables still win. To use the keychain anyway: `DEV_KEY_STORE=keychain`. [[keys]]

## Terminal

- `TERM=linux` (the text console), `TERM=dumb`, or a `C`/`POSIX`/Latin-1 locale switch dev to ASCII symbols (`+ x > [x]`) and plain borders. `DEV_ASCII=1` forces ASCII; `DEV_UNICODE=1` forces Unicode. `NO_COLOR` turns colour off. [[platform]]
- Wayland and X11 need nothing special: dev draws in the terminal and never touches the clipboard.

## Editors

`dev open` picks the first installed of `code`, `code-oss`, `codium`, `vscodium`, JetBrains launchers, `zed`, `subl`, `kate`, `gnome-text-editor`, `gedit`; then `$VISUAL` / `$EDITOR`; then `nvim`, `hx`, `micro`, `vim`, `nano`. Terminal editors get the terminal and dev waits for them. Pin one with `dev config set editor nvim`. [[integration-editors]]

## GPUs and local models

`dev doctor` shows GPU memory. NVIDIA: `nvidia-smi` (package `nvidia-utils`). AMD: read from `/sys/class/drm/card*/device/mem_info_vram_total`, no tools needed. Intel and Apple are not detected: set `dev config set hardware.vram_gb 12`. [[hardware]]

## Docker

`dev ship`'s image step checks the daemon first and explains the two usual problems: not running (`sudo systemctl enable --now docker.service`) and no permission (`sudo usermod -aG docker $USER`, then log in again). [[integration-docker]]

## Missing tools

`dev doctor` prints the install command for your distribution next to every missing tool: `sudo pacman -S github-cli`, `sudo apt install gh`, `sudo dnf install gh`, and so on. Distribution detection reads `/etc/os-release`, including `ID_LIKE=arch` for Manjaro, EndeavourOS, CachyOS and friends. [[platform]]

## Release zips

Zips made by [[dev ship]] keep executable bits, so scripts still run after unzipping on Linux and macOS. [[zipper]]

See also [[Windows Notes]].
