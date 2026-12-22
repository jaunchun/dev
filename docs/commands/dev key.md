# dev key

Store API keys: in the OS keychain on Windows and macOS, in a private file on Linux.

```
dev key set [PROVIDER]    # typed hidden, never echoed
dev key rm PROVIDER
dev key list              # where each key comes from; never prints a key
```

An environment variable always wins over a stored key, so CI and one-off overrides work ([[Provider Resolution]]). `dev key set` tells you where the key went. On Linux that is `~/.dev/keys.toml` (mode 600), because the Linux keychain backend that works everywhere forgets keys at reboot; `DEV_KEY_STORE=keychain` or `file` overrides the choice. `dev doctor` shows the location. Files: `src/commands/key.rs`, [[keys]]. See [[Linux Notes]].
