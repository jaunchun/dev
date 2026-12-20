//! Doc: docs/modules/integration-pil.md
use super::{available, capture, run_visible};
use crate::project;
use anyhow::Result;
use std::path::Path;

pub fn is_pil_project(root: &Path) -> bool {
    project::has_pil(root)
}

pub fn installed() -> bool {
    available("pil")
}

pub fn usable(root: &Path, enabled: bool) -> bool {
    enabled && is_pil_project(root) && installed()
}

pub fn status(root: &Path) -> Option<String> {
    capture("pil", &["status"], root).ok().filter(|s| !s.is_empty())
}

pub fn push(root: &Path) -> Result<()> {
    run_visible("pil", &["push"], root)
}

pub fn init(root: &Path) -> Result<()> {
    run_visible("pil", &["init"], root)
}
