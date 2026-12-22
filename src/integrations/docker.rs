//! Doc: docs/modules/integration-docker.md
use super::{available, capture, run_visible};
use anyhow::Result;
use std::path::Path;

pub fn usable(root: &Path, enabled: bool) -> bool {
    enabled && root.join("Dockerfile").exists() && available("docker")
}

pub fn image_name(project: &str) -> String {
    let cleaned: String = project
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
        .collect();
    cleaned.trim_matches(|c| c == '-' || c == '.').to_string()
}

/// Ask the daemon whether it is reachable before a long build, and turn the usual failures into a fix.
pub fn preflight(root: &Path) -> Result<()> {
    match capture("docker", &["info", "--format", "{{.ServerVersion}}"], root) {
        Ok(_) => Ok(()),
        Err(e) => match crate::platform::docker_hint(&e.to_string()) {
            Some(hint) => Err(anyhow::anyhow!("docker is installed but {hint}")),
            None => Err(e),
        },
    }
}

pub fn build(root: &Path, project: &str, version: &str) -> Result<String> {
    preflight(root)?;
    let name = image_name(project);
    let versioned = format!("{name}:{version}");
    let latest = format!("{name}:latest");
    run_visible("docker", &["build", "-t", &versioned, "-t", &latest, "."], root)?;
    Ok(versioned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_names_are_docker_safe() {
        assert_eq!(image_name("My Cool App"), "my-cool-app");
        assert_eq!(image_name("dev_cli"), "dev_cli");
    }
}
