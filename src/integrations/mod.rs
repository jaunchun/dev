//! Doc: docs/modules/integrations.md
pub mod docker;
pub mod editors;
pub mod forge;
pub mod pil;
pub mod publish;
pub mod vault;

use anyhow::{anyhow, Result};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn which(cmd: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or(".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .map(|s| s.to_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    for dir in std::env::split_paths(&paths) {
        for ext in &exts {
            let candidate = dir.join(format!("{cmd}{ext}"));
            if candidate.is_file() && is_executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).map(|m| m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable(_p: &Path) -> bool {
    true
}

pub fn available(cmd: &str) -> bool {
    which(cmd).is_some()
}

fn command(cmd: &str, args: &[&str]) -> Command {
    if cfg!(windows) && which(cmd).map(|p| p.extension().map_or(false, |e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))).unwrap_or(false) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(cmd).args(args);
        c
    } else {
        let mut c = Command::new(cmd);
        c.args(args);
        c
    }
}

pub fn capture(cmd: &str, args: &[&str], cwd: &Path) -> Result<String> {
    let out = command(cmd, args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| anyhow!("could not run {cmd}: {e}"))?;
    if !out.status.success() {
        return Err(anyhow!("{cmd} {} failed: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

pub fn run_visible(cmd: &str, args: &[&str], cwd: &Path) -> Result<()> {
    let status = command(cmd, args)
        .current_dir(cwd)
        .status()
        .map_err(|e| anyhow!("could not run {cmd}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(anyhow!("{cmd} {} exited with {}", args.join(" "), status))
    }
}

pub fn spawn_detached(cmd: &str, args: &[&str], cwd: &Path) -> Result<()> {
    command(cmd, args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| anyhow!("could not start {cmd}: {e}"))?;
    Ok(())
}
