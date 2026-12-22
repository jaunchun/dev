# keys

`src/llm/keys.rs`. `get`, `set`, `remove` for API keys, with two stores:

- **Keychain** (Windows Credential Manager, macOS Keychain) through the `keyring` crate, service `dev-cli`, account = provider id; behind the default-on `keychain` cargo feature.
- **File** `~/.dev/keys.toml` (`$XDG_DATA_HOME/dev/keys.toml` with XDG): a TOML table of `provider = "key"`, created with mode 600 and tightened again if you loosen it. Default on Linux, and anywhere the build has no keychain.

`pick_store(DEV_KEY_STORE, linux, keychain_built)` decides (pure, tested). `get` checks the chosen store, then the other, so keys saved by an older build still work. `remove` clears both. Why a file on Linux: the portable Linux keychain backend (the kernel keyring) is wiped at reboot and the Secret Service is not everywhere; the file is what `gh` and `aws` do. Used by [[providers]] and [[dev key]].
