# dev key

Store API keys in the OS keychain (Windows Credential Manager, macOS Keychain, Linux keyutils).

```
dev key set [PROVIDER]    # typed hidden, never echoed
dev key rm PROVIDER
dev key list              # where each key comes from; never prints a key
```

An environment variable always wins over the keychain, so CI and one-off overrides work ([[Provider Resolution]]). The service name in the keychain is `dev-cli`, the account is the provider id. Files: `src/commands/key.rs`, [[keys]].
