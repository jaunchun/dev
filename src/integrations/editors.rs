//! Doc: docs/modules/integration-editors.md
use super::{available, spawn_detached};
use anyhow::{bail, Result};
use std::path::Path;

pub const KNOWN: &[(&str, &str)] = &[
    ("code", "VS Code"),
    ("code-oss", "Code - OSS"),
    ("codium", "VSCodium"),
    ("vscodium", "VSCodium"),
    ("rustrover", "RustRover"),
    ("idea", "IntelliJ IDEA"),
    ("clion", "CLion"),
    ("pycharm", "PyCharm"),
    ("webstorm", "WebStorm"),
    ("zed", "Zed"),
    ("subl", "Sublime Text"),
    ("kate", "Kate"),
    ("gnome-text-editor", "GNOME Text Editor"),
    ("gedit", "gedit"),
    ("nvim", "Neovim"),
    ("hx", "Helix"),
    ("micro", "micro"),
    ("vim", "Vim"),
    ("nano", "nano"),
];

/// Editors that draw in the terminal itself: dev must hand them the terminal and wait for them.
pub const TERMINAL: &[&str] = &["nvim", "vim", "vi", "nano", "hx", "helix", "micro", "emacs", "kak", "joe", "ne"];

/// The first word of `$VISUAL` or `$EDITOR`, like `nvim` from `nvim -u NONE`.
pub fn from_environment(get: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    ["VISUAL", "EDITOR"].iter().find_map(|k| get(k).and_then(|v| v.split_whitespace().next().map(|w| w.rsplit(['/', '\\']).next().unwrap_or(w).to_string()))).filter(|w| !w.is_empty())
}

pub fn detect(setting: &str) -> Option<String> {
    if setting != "auto" && !setting.is_empty() {
        return Some(setting.to_string());
    }
    // graphical editors first, then what the person set in the environment, then terminal editors
    let (graphical, terminal): (Vec<_>, Vec<_>) = KNOWN.iter().partition(|(c, _)| !TERMINAL.contains(c));
    graphical
        .iter()
        .find(|(cmd, _)| available(cmd))
        .map(|(c, _)| c.to_string())
        .or_else(|| from_environment(&|k| std::env::var(k).ok()).filter(|e| available(e)))
        .or_else(|| terminal.iter().find(|(cmd, _)| available(cmd)).map(|(c, _)| c.to_string()))
}

pub fn open(editor: &str, path: &Path) -> Result<()> {
    if !available(editor) {
        bail!("editor '{editor}' is not on your PATH (set `editor` in ~/.devrc.toml)");
    }
    let p = path.to_string_lossy().to_string();
    // the working folder must be a folder: `dev config edit` hands over a file
    let cwd = if path.is_dir() { path } else { path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(|| Path::new(".")) };
    if TERMINAL.contains(&editor) {
        super::run_visible(editor, &[p.as_str()], cwd)
    } else {
        spawn_detached(editor, &[p.as_str()], cwd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_editor_comes_from_visual_or_editor_in_that_order() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        assert_eq!(from_environment(&env(&[("EDITOR", "nvim")])).as_deref(), Some("nvim"));
        assert_eq!(from_environment(&env(&[("EDITOR", "nano"), ("VISUAL", "/usr/bin/code --wait")])).as_deref(), Some("code"));
        assert_eq!(from_environment(&env(&[("EDITOR", "nvim -u NONE")])).as_deref(), Some("nvim"));
        assert_eq!(from_environment(&env(&[("EDITOR", "")])), None);
        assert_eq!(from_environment(&env(&[])), None);
    }

    #[test]
    fn terminal_editors_are_known_and_arch_variants_are_listed() {
        for e in ["nvim", "hx", "micro", "emacs"] {
            assert!(TERMINAL.contains(&e), "{e}");
        }
        let names: Vec<&str> = KNOWN.iter().map(|(c, _)| *c).collect();
        for e in ["code-oss", "vscodium", "kate", "zed"] {
            assert!(names.contains(&e), "{e}");
        }
    }

    #[test]
    fn explicit_editor_setting_is_returned_as_is() {
        assert_eq!(detect("rustrover").as_deref(), Some("rustrover"));
    }
}
