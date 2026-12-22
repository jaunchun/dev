#!/usr/bin/env bash
# Build dev from this folder and install it, with shell completions.
# Works on Arch (and its derivatives), Debian/Ubuntu, Fedora, openSUSE, Alpine and macOS.
#
#   ./install.sh                       install into ~/.local (no sudo)
#   sudo ./install.sh --prefix /usr/local
#   ./install.sh --uninstall           remove what this script installed
#   ./install.sh --debug               quick unoptimised build (for trying things out)
#   ./install.sh --no-completions
set -euo pipefail

PREFIX="${PREFIX:-$HOME/.local}"
PROFILE=release
COMPLETIONS=1
UNINSTALL=0

while [ $# -gt 0 ]; do
  case "$1" in
    --prefix) PREFIX="${2:?--prefix needs a folder}"; shift 2 ;;
    --debug) PROFILE=debug; shift ;;
    --no-completions) COMPLETIONS=0; shift ;;
    --uninstall) UNINSTALL=1; shift ;;
    -h|--help) sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "install.sh: unknown option '$1' (try --help)" >&2; exit 2 ;;
  esac
done

DESTDIR="${DESTDIR:-}"
BIN_DIR="$DESTDIR$PREFIX/bin"

# Completion folders: system prefixes use the vendor folders, user prefixes use the per-user ones.
case "$PREFIX" in
  /usr|/usr/local)
    BASH_DIR="$DESTDIR$PREFIX/share/bash-completion/completions"
    ZSH_DIR="$DESTDIR$PREFIX/share/zsh/site-functions"
    FISH_DIR="$DESTDIR$PREFIX/share/fish/vendor_completions.d" ;;
  *)
    DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
    BASH_DIR="$DESTDIR$DATA/bash-completion/completions"
    ZSH_DIR="$DESTDIR$PREFIX/share/zsh/site-functions"
    FISH_DIR="$DESTDIR$DATA/fish/completions" ;;
esac

if [ "$UNINSTALL" = 1 ]; then
  rm -fv "$BIN_DIR/dev" "$BASH_DIR/dev" "$ZSH_DIR/_dev" "$FISH_DIR/dev.fish"
  echo "Removed. Your settings (~/.devrc.toml, ~/.dev) were left alone."
  exit 0
fi

hint_for() {
  # print the install command for a missing tool on this distro
  local id="" like=""
  if [ -r /etc/os-release ]; then
    id="$(. /etc/os-release; echo "${ID:-}")"
    like="$(. /etc/os-release; echo "${ID_LIKE:-}")"
  fi
  case " $id $like " in
    *" arch "*|*" manjaro "*|*" endeavouros "*|*" cachyos "*) echo "sudo pacman -S --needed rust base-devel git" ;;
    *" debian "*|*" ubuntu "*) echo "sudo apt install cargo build-essential git" ;;
    *" fedora "*|*" rhel "*) echo "sudo dnf install cargo gcc git" ;;
    *" suse "*|*" opensuse"*) echo "sudo zypper install cargo gcc git" ;;
    *" alpine "*) echo "sudo apk add cargo build-base git" ;;
    *) if [ "$(uname)" = Darwin ]; then echo "brew install rust git"; else echo "install Rust from https://rustup.rs and a C compiler (gcc or clang)"; fi ;;
  esac
}

if ! command -v cargo >/dev/null 2>&1; then
  echo "install.sh: cargo (Rust) was not found. Install it with:  $(hint_for)" >&2
  exit 1
fi
if ! command -v cc >/dev/null 2>&1 && ! command -v gcc >/dev/null 2>&1 && ! command -v clang >/dev/null 2>&1; then
  echo "install.sh: no C compiler found (the Lua themes are built from source). Install one with:  $(hint_for)" >&2
  exit 1
fi

cd "$(dirname "$0")"
LOCKED=""
[ -f Cargo.lock ] && LOCKED="--locked"
echo "==> building dev ($PROFILE)"
if [ "$PROFILE" = release ]; then
  cargo build --release $LOCKED
  OUT="${CARGO_TARGET_DIR:-target}/release/dev"
else
  cargo build $LOCKED
  OUT="${CARGO_TARGET_DIR:-target}/debug/dev"
fi

echo "==> installing to $BIN_DIR"
install -Dm755 "$OUT" "$BIN_DIR/dev"

if [ "$COMPLETIONS" = 1 ]; then
  echo "==> installing shell completions"
  install -d "$BASH_DIR" "$ZSH_DIR" "$FISH_DIR"
  "$OUT" completions bash > "$BASH_DIR/dev"
  "$OUT" completions zsh > "$ZSH_DIR/_dev"
  "$OUT" completions fish > "$FISH_DIR/dev.fish"
fi

echo
echo "dev $("$OUT" --version | awk '{print $2}') installed."
case ":$PATH:" in
  *":$PREFIX/bin:"*) ;;
  *) echo "Note: $PREFIX/bin is not on your PATH. Add this to your shell profile:  export PATH=\"$PREFIX/bin:\$PATH\"" ;;
esac
if [ "$COMPLETIONS" = 1 ] && [ "${PREFIX#/usr}" = "$PREFIX" ]; then
  echo "zsh: add  fpath=($ZSH_DIR \$fpath)  before 'compinit' in ~/.zshrc to enable completions."
fi
echo "Next: run 'dev doctor' to check your tools, then 'dev' to start."
