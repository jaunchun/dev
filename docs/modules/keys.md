# keys

`src/llm/keys.rs`. `get`, `set`, `remove` over the OS keychain (service `dev-cli`, account = provider id) through the `keyring` crate, behind the default-on `keychain` cargo feature. Without the feature they return nothing or an error that points to environment variables. Used by [[providers]] and [[dev key]].
