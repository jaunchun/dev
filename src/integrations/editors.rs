//! Doc: docs/modules/integration-editors.md
use super::{available, spawn_detached};
use anyhow::{bail, Result};
use std::path::Path;

pub const KNOWN: &[(&str, &str)] = &[
    ("code", "VS Code"),
    ("codium", "VSCodium"),
    ("rustrover", "RustRover"),
    ("idea", "IntelliJ IDEA"),
    ("clion", "CLion"),
    ("pycharm", "PyCharm"),
    ("webstorm", "WebStorm"),
    ("zed", "Zed"),
    ("nvim", "Neovim"),
];

pub fn detect(setting: &str) -> Option<String> {
    if setting != "auto" && !setting.is_empty() {
        return Some(setting.to_string());
    }
    KNOWN.iter().find(|(cmd, _)| available(cmd)).map(|(c, _)| c.to_string())
}

pub fn open(editor: &str, path: &Path) -> Result<()> {
    if !available(editor) {
        bail!("editor '{editor}' is not on your PATH (set `editor` in ~/.devrc.toml)");
    }
    let p = path.to_string_lossy().to_string();
    if matches!(editor, "nvim" | "vim" | "nano") {
        super::run_visible(editor, &[p.as_str()], path)
    } else {
        spawn_detached(editor, &[p.as_str()], path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_editor_setting_is_returned_as_is() {
        assert_eq!(detect("rustrover").as_deref(), Some("rustrover"));
    }
}
