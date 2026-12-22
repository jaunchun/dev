//! Doc: docs/modules/keys.md
//!
//! Where API keys are kept. Windows and macOS use the system keychain. On Linux the keychain backend that works
//! everywhere (the kernel keyring) forgets everything at reboot and a Secret Service (GNOME Keyring, KWallet,
//! KeePassXC) is not on every machine, so dev keeps keys in a private file instead: `~/.dev/keys.toml`,
//! readable only by you, the same approach `gh` and `aws` take. `DEV_KEY_STORE=keychain` or `file` overrides this.
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(feature = "keychain")]
const SERVICE: &str = "dev-cli";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    File,
    Keychain,
}

/// `choice` is the value of DEV_KEY_STORE (if any).
pub fn pick_store(choice: Option<&str>, linux: bool, keychain_built: bool) -> Store {
    match choice.map(|c| c.trim().to_lowercase()).as_deref() {
        Some("file") => Store::File,
        Some("keychain") if keychain_built => Store::Keychain,
        _ => {
            if linux || !keychain_built {
                Store::File
            } else {
                Store::Keychain
            }
        }
    }
}

pub fn store() -> Store {
    pick_store(std::env::var("DEV_KEY_STORE").ok().as_deref(), cfg!(target_os = "linux"), cfg!(feature = "keychain"))
}

pub fn file_path() -> PathBuf {
    crate::config::data_dir().join("keys.toml")
}

/// A sentence for `dev doctor` and `dev key`.
pub fn backend_description() -> String {
    match store() {
        Store::File => format!("{} (a private file, readable only by you)", file_path().display()),
        Store::Keychain => "the OS keychain".to_string(),
    }
}

fn read_file(path: &Path) -> BTreeMap<String, String> {
    fs::read_to_string(path).ok().and_then(|t| toml::from_str::<BTreeMap<String, String>>(&t).ok()).unwrap_or_default()
}

fn write_file(path: &Path, map: &BTreeMap<String, String>) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let text = toml::to_string(map)?;
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path).with_context(|| format!("writing {}", path.display()))?;
        f.write_all(text.as_bytes())?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn file_get(path: &Path, provider: &str) -> Option<String> {
    read_file(path).get(provider).cloned().filter(|s| !s.is_empty())
}

pub fn file_set(path: &Path, provider: &str, secret: &str) -> Result<()> {
    let mut map = read_file(path);
    map.insert(provider.to_string(), secret.to_string());
    write_file(path, &map)
}

pub fn file_remove(path: &Path, provider: &str) -> Result<bool> {
    let mut map = read_file(path);
    let had = map.remove(provider).is_some();
    if had {
        write_file(path, &map)?;
    }
    Ok(had)
}

#[cfg(feature = "keychain")]
fn keychain_get(provider: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, provider).ok()?.get_password().ok().filter(|s| !s.is_empty())
}

#[cfg(not(feature = "keychain"))]
fn keychain_get(_provider: &str) -> Option<String> {
    None
}

#[cfg(feature = "keychain")]
fn keychain_set(provider: &str, secret: &str) -> Result<()> {
    keyring::Entry::new(SERVICE, provider)?.set_password(secret)?;
    Ok(())
}

#[cfg(not(feature = "keychain"))]
fn keychain_set(_provider: &str, _secret: &str) -> Result<()> {
    anyhow::bail!("this build has no OS keychain support; use the key file or an environment variable")
}

#[cfg(feature = "keychain")]
fn keychain_remove(provider: &str) -> Result<bool> {
    match keyring::Entry::new(SERVICE, provider)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

#[cfg(not(feature = "keychain"))]
fn keychain_remove(_provider: &str) -> Result<bool> {
    Ok(false)
}

/// The stored key: from the chosen store first, then from the other one (so keys saved by an older build still work).
pub fn get(provider: &str) -> Option<String> {
    match store() {
        Store::File => file_get(&file_path(), provider).or_else(|| keychain_get(provider)),
        Store::Keychain => keychain_get(provider).or_else(|| file_get(&file_path(), provider)),
    }
}

pub fn set(provider: &str, secret: &str) -> Result<()> {
    match store() {
        Store::File => file_set(&file_path(), provider, secret),
        Store::Keychain => keychain_set(provider, secret),
    }
}

pub fn remove(provider: &str) -> Result<()> {
    let from_file = file_remove(&file_path(), provider)?;
    let from_keychain = keychain_remove(provider).unwrap_or(false);
    if !from_file && !from_keychain {
        anyhow::bail!("no stored key for {provider}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_uses_the_file_and_other_systems_use_the_keychain() {
        assert_eq!(pick_store(None, true, true), Store::File);
        assert_eq!(pick_store(None, false, true), Store::Keychain);
        assert_eq!(pick_store(None, false, false), Store::File, "no keychain in the build: the file");
        assert_eq!(pick_store(Some("keychain"), true, true), Store::Keychain, "an explicit choice wins");
        assert_eq!(pick_store(Some("FILE"), false, true), Store::File);
        assert_eq!(pick_store(Some("keychain"), true, false), Store::File, "cannot use what is not built");
        assert_eq!(pick_store(Some("nonsense"), true, true), Store::File);
    }

    #[test]
    fn keys_roundtrip_through_the_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sub/keys.toml");
        assert_eq!(file_get(&p, "anthropic"), None);
        file_set(&p, "anthropic", "sk-one").unwrap();
        file_set(&p, "openai", "sk-two").unwrap();
        assert_eq!(file_get(&p, "anthropic").as_deref(), Some("sk-one"));
        file_set(&p, "anthropic", "sk-new").unwrap();
        assert_eq!(file_get(&p, "anthropic").as_deref(), Some("sk-new"));
        assert_eq!(file_get(&p, "openai").as_deref(), Some("sk-two"));
        assert!(file_remove(&p, "openai").unwrap());
        assert!(!file_remove(&p, "openai").unwrap());
        assert_eq!(file_get(&p, "openai"), None);
        assert_eq!(file_get(&p, "anthropic").as_deref(), Some("sk-new"));
    }

    #[cfg(unix)]
    #[test]
    fn the_key_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("keys.toml");
        file_set(&p, "a", "secret").unwrap();
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
        file_set(&p, "b", "secret2").unwrap();
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600, "a loosened file is tightened again");
    }

    #[test]
    fn odd_names_and_values_survive() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("keys.toml");
        file_set(&p, "my host", "a\"b\\c=d").unwrap();
        assert_eq!(file_get(&p, "my host").as_deref(), Some("a\"b\\c=d"));
    }
}
