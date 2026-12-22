# platform

`src/platform.rs`. What depends on the operating system, as pure functions.

- `package_manager_from_os_release(text)`: reads `ID` and `ID_LIKE`; Arch and everything that says `arch` (Manjaro, EndeavourOS, CachyOS, Garuda, Artix) is pacman; Debian family apt; Fedora family dnf; openSUSE zypper; Alpine apk. `current_package_manager()` adds Homebrew on macOS and winget on Windows.
- `install_hint(tool)`: `sudo pacman -S github-cli` for `gh` on Arch, `sudo apt install gh` on Ubuntu... A tool with no simple package on a distribution returns nothing rather than a made-up command. Shown by [[dev doctor]] and in publish blockers ([[integration-publish]]).
- `unicode_ok(env)`: false for `TERM=linux` or `dumb` and for C/POSIX/Latin-1 locales; `DEV_ASCII` / `DEV_UNICODE` override. [[ctx]] swaps in `Symbols::ascii()` and plain borders when false.
- `docker_hint(stderr)`: the fix for "permission denied" and "cannot connect to the Docker daemon" ([[integration-docker]]).

See [[Linux Notes]].
