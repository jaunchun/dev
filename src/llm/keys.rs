//! Doc: docs/modules/keys.md
use anyhow::Result;

const SERVICE: &str = "dev-cli";

#[cfg(feature = "keychain")]
pub fn get(provider: &str) -> Option<String> {
    keyring::Entry::new(SERVICE, provider).ok()?.get_password().ok().filter(|s| !s.is_empty())
}

#[cfg(feature = "keychain")]
pub fn set(provider: &str, secret: &str) -> Result<()> {
    keyring::Entry::new(SERVICE, provider)?.set_password(secret)?;
    Ok(())
}

#[cfg(feature = "keychain")]
pub fn remove(provider: &str) -> Result<()> {
    keyring::Entry::new(SERVICE, provider)?.delete_credential()?;
    Ok(())
}

#[cfg(not(feature = "keychain"))]
pub fn get(_provider: &str) -> Option<String> {
    None
}

#[cfg(not(feature = "keychain"))]
pub fn set(_provider: &str, _secret: &str) -> Result<()> {
    anyhow::bail!("this build has no OS keychain support; use an environment variable instead")
}

#[cfg(not(feature = "keychain"))]
pub fn remove(_provider: &str) -> Result<()> {
    anyhow::bail!("this build has no OS keychain support")
}
