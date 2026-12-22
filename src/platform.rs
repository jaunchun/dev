//! Doc: docs/modules/platform.md
//!
//! The parts of dev that depend on the operating system: which package manager to suggest, whether the terminal
//! can draw Unicode symbols, and how to explain the usual Docker problems on Linux. Everything here is pure
//! (it takes its inputs as arguments) so it can be tested on any machine.
use std::fs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageManager {
    Pacman,
    Apt,
    Dnf,
    Zypper,
    Apk,
    Brew,
    Winget,
}

/// Read `ID=` and `ID_LIKE=` from the text of /etc/os-release and decide which package manager the distro uses.
/// Arch derivatives (Manjaro, EndeavourOS, CachyOS, Garuda...) list `arch` in ID_LIKE.
pub fn package_manager_from_os_release(text: &str) -> Option<PackageManager> {
    let mut ids: Vec<String> = Vec::new();
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("ID=").or_else(|| line.strip_prefix("ID_LIKE=")) {
            ids.extend(v.trim_matches(|c| c == '"' || c == '\'').split_whitespace().map(|s| s.to_lowercase()));
        }
    }
    for id in &ids {
        match id.as_str() {
            "arch" | "archarm" | "manjaro" | "endeavouros" | "cachyos" | "garuda" | "artix" | "arcolinux" => return Some(PackageManager::Pacman),
            "debian" | "ubuntu" | "linuxmint" | "pop" | "raspbian" | "elementary" | "kali" => return Some(PackageManager::Apt),
            "fedora" | "rhel" | "centos" | "rocky" | "almalinux" | "nobara" => return Some(PackageManager::Dnf),
            "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" | "suse" | "sles" => return Some(PackageManager::Zypper),
            "alpine" => return Some(PackageManager::Apk),
            _ => {}
        }
    }
    None
}

pub fn current_package_manager() -> Option<PackageManager> {
    if cfg!(windows) {
        Some(PackageManager::Winget)
    } else if cfg!(target_os = "macos") {
        Some(PackageManager::Brew)
    } else {
        fs::read_to_string("/etc/os-release").ok().and_then(|t| package_manager_from_os_release(&t))
    }
}

/// The command that installs `tool`, for the given package manager. `tool` is the program name dev looks for.
pub fn install_hint_for(tool: &str, pm: PackageManager) -> Option<String> {
    use PackageManager::*;
    // (pacman, apt, dnf, zypper, apk, brew, winget); an empty string means "no simple package"
    let row: [&str; 7] = match tool {
        "git" => ["git", "git", "git", "git", "git", "git", "Git.Git"],
        "gh" => ["github-cli", "gh", "gh", "gh", "github-cli", "gh", "GitHub.cli"],
        "glab" => ["glab", "", "glab", "glab", "glab", "glab", "GLab.GLab"],
        "docker" => ["docker", "docker.io", "docker", "docker", "docker", "--cask docker", "Docker.DockerDesktop"],
        "nvidia-smi" => ["nvidia-utils", "nvidia-utils-535", "xorg-x11-drv-nvidia-cuda", "", "", "", ""],
        "cargo" | "rustc" => ["rust", "cargo", "cargo", "cargo", "cargo", "rust", "Rustlang.Rustup"],
        "npm" | "node" => ["npm", "npm", "npm", "npm", "npm", "node", "OpenJS.NodeJS"],
        "python3" | "python" => ["python", "python3", "python3", "python3", "python3", "python", "Python.Python.3.12"],
        "twine" | "python-build" => ["python-twine python-build", "twine python3-build", "twine python3-build", "python3-twine python3-build", "", "twine", ""],
        "nvim" => ["neovim", "neovim", "neovim", "neovim", "neovim", "neovim", "Neovim.Neovim"],
        _ => return None,
    };
    let idx = match pm {
        Pacman => 0,
        Apt => 1,
        Dnf => 2,
        Zypper => 3,
        Apk => 4,
        Brew => 5,
        Winget => 6,
    };
    let pkg = row[idx];
    if pkg.is_empty() {
        return None;
    }
    Some(match pm {
        Pacman => format!("sudo pacman -S {pkg}"),
        Apt => format!("sudo apt install {pkg}"),
        Dnf => format!("sudo dnf install {pkg}"),
        Zypper => format!("sudo zypper install {pkg}"),
        Apk => format!("sudo apk add {pkg}"),
        Brew => format!("brew install {pkg}"),
        Winget => format!("winget install {pkg}"),
    })
}

/// "sudo pacman -S git" for the machine dev is running on, if the distro is known.
pub fn install_hint(tool: &str) -> Option<String> {
    current_package_manager().and_then(|pm| install_hint_for(tool, pm))
}

/// Can this terminal draw the Unicode symbols (check marks, box lines)? `get` looks up an environment variable.
/// An explicit `DEV_ASCII` / `DEV_UNICODE` always wins. The bare Linux console (`TERM=linux`) and `TERM=dumb`
/// have no such glyphs, and a `C`/`POSIX` or Latin-1 locale cannot print them either.
pub fn unicode_ok(get: &dyn Fn(&str) -> Option<String>) -> bool {
    let truthy = |k: &str| get(k).map_or(false, |v| !v.is_empty() && v != "0");
    if truthy("DEV_ASCII") {
        return false;
    }
    if truthy("DEV_UNICODE") {
        return true;
    }
    if cfg!(windows) {
        return true;
    }
    if matches!(get("TERM").as_deref(), Some("linux") | Some("dumb")) {
        return false;
    }
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| get(k).filter(|v| !v.is_empty()));
    match locale {
        None => true,
        Some(l) => {
            let l = l.to_lowercase();
            l.contains("utf-8") || l.contains("utf8")
        }
    }
}

pub fn unicode_ok_here() -> bool {
    unicode_ok(&|k| std::env::var(k).ok())
}

/// Explain what a failing `docker info` means and how to fix it on Linux.
pub fn docker_hint(stderr: &str) -> Option<String> {
    let s = stderr.to_lowercase();
    if s.contains("permission denied") {
        Some("your user cannot talk to the Docker daemon. Add yourself to the docker group and log in again: `sudo usermod -aG docker $USER` (on Arch: then `newgrp docker` or re-login)".to_string())
    } else if s.contains("cannot connect to the docker daemon") || s.contains("is the docker daemon running") {
        Some("the Docker daemon is not running. Start it with `sudo systemctl enable --now docker.service`".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn arch_and_its_children_use_pacman() {
        assert_eq!(package_manager_from_os_release("NAME=\"Arch Linux\"\nID=arch\n"), Some(PackageManager::Pacman));
        assert_eq!(package_manager_from_os_release("NAME=\"EndeavourOS\"\nID=endeavouros\nID_LIKE=arch\n"), Some(PackageManager::Pacman));
        assert_eq!(package_manager_from_os_release("ID=manjaro\nID_LIKE=arch\n"), Some(PackageManager::Pacman));
        assert_eq!(package_manager_from_os_release("ID=cachyos\nID_LIKE=\"arch\"\n"), Some(PackageManager::Pacman));
        assert_eq!(package_manager_from_os_release("ID=someunknownthing\nID_LIKE=\"arch\"\n"), Some(PackageManager::Pacman), "ID_LIKE decides for unknown derivatives");
    }

    #[test]
    fn other_distros_are_recognised() {
        assert_eq!(package_manager_from_os_release("ID=ubuntu\nID_LIKE=debian\n"), Some(PackageManager::Apt));
        assert_eq!(package_manager_from_os_release("ID=fedora\n"), Some(PackageManager::Dnf));
        assert_eq!(package_manager_from_os_release("ID=opensuse-tumbleweed\nID_LIKE=\"opensuse suse\"\n"), Some(PackageManager::Zypper));
        assert_eq!(package_manager_from_os_release("ID=alpine\n"), Some(PackageManager::Apk));
        assert_eq!(package_manager_from_os_release("ID=nixos\n"), None);
        assert_eq!(package_manager_from_os_release(""), None);
    }

    #[test]
    fn hints_use_the_package_names_of_each_distro() {
        assert_eq!(install_hint_for("git", PackageManager::Pacman).as_deref(), Some("sudo pacman -S git"));
        assert_eq!(install_hint_for("gh", PackageManager::Pacman).as_deref(), Some("sudo pacman -S github-cli"));
        assert_eq!(install_hint_for("gh", PackageManager::Apt).as_deref(), Some("sudo apt install gh"));
        assert_eq!(install_hint_for("nvidia-smi", PackageManager::Pacman).as_deref(), Some("sudo pacman -S nvidia-utils"));
        assert_eq!(install_hint_for("twine", PackageManager::Pacman).as_deref(), Some("sudo pacman -S python-twine python-build"));
        assert_eq!(install_hint_for("docker", PackageManager::Brew).as_deref(), Some("brew install --cask docker"));
        assert_eq!(install_hint_for("git", PackageManager::Winget).as_deref(), Some("winget install Git.Git"));
        assert_eq!(install_hint_for("glab", PackageManager::Apt), None, "no simple package: no made-up hint");
        assert_eq!(install_hint_for("nonexistent-tool", PackageManager::Pacman), None);
    }

    #[test]
    fn the_linux_console_and_c_locale_get_ascii() {
        if cfg!(windows) {
            return;
        }
        assert!(unicode_ok(&env(&[("TERM", "xterm-256color"), ("LANG", "en_US.UTF-8")])));
        assert!(unicode_ok(&env(&[("TERM", "alacritty"), ("LC_ALL", "C.UTF-8")])));
        assert!(unicode_ok(&env(&[("TERM", "xterm"), ("LANG", "pl_PL.utf8")])));
        assert!(!unicode_ok(&env(&[("TERM", "linux"), ("LANG", "en_US.UTF-8")])), "the bare Linux console has no such glyphs");
        assert!(!unicode_ok(&env(&[("TERM", "dumb")])));
        assert!(!unicode_ok(&env(&[("TERM", "xterm"), ("LANG", "C")])));
        assert!(!unicode_ok(&env(&[("TERM", "xterm"), ("LANG", "en_US.ISO-8859-1")])));
        assert!(unicode_ok(&env(&[("TERM", "xterm")])), "no locale at all: assume a modern terminal");
        assert!(!unicode_ok(&env(&[("LANG", "en_US.UTF-8"), ("LC_ALL", "POSIX")])), "LC_ALL beats LANG");
    }

    #[test]
    fn the_user_can_force_either_way() {
        assert!(!unicode_ok(&env(&[("DEV_ASCII", "1"), ("LANG", "en_US.UTF-8")])));
        assert!(unicode_ok(&env(&[("DEV_UNICODE", "1"), ("TERM", "linux"), ("LANG", "C")])));
        assert!(unicode_ok(&env(&[("DEV_ASCII", "0"), ("LANG", "en_US.UTF-8")])));
    }

    #[test]
    fn docker_problems_get_a_plain_fix() {
        let p = docker_hint("permission denied while trying to connect to the Docker daemon socket at unix:///var/run/docker.sock").unwrap();
        assert!(p.contains("usermod -aG docker"));
        let d = docker_hint("Cannot connect to the Docker daemon at unix:///var/run/docker.sock. Is the docker daemon running?").unwrap();
        assert!(d.contains("systemctl enable --now docker.service"));
        assert_eq!(docker_hint("something else"), None);
    }
}
