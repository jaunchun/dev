//! Doc: docs/modules/hardware.md
use crate::config::Config;
use std::process::Command;

#[derive(Debug, Clone, Copy, Default)]
pub struct Hardware {
    pub vram_gb: Option<f32>,
}

pub fn parse_nvidia_smi(text: &str) -> Option<f32> {
    text.lines()
        .filter_map(|l| l.trim().parse::<f32>().ok())
        .fold(None, |best: Option<f32>, mib| Some(best.map_or(mib, |b| b.max(mib))))
        .map(|mib| mib / 1024.0)
}

/// AMD GPUs on Linux report their memory in bytes under /sys/class/drm/card*/device/mem_info_vram_total
/// (no extra tools needed). `files` are the contents of those files; the biggest card wins.
pub fn parse_amdgpu_vram(files: &[String]) -> Option<f32> {
    files.iter().filter_map(|t| t.trim().parse::<u64>().ok()).filter(|b| *b > 0).max().map(|b| b as f32 / 1024.0 / 1024.0 / 1024.0)
}

pub fn amdgpu_vram_in(drm_dir: &std::path::Path) -> Option<f32> {
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(drm_dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("card") && !name.contains('-') {
            if let Ok(t) = std::fs::read_to_string(entry.path().join("device/mem_info_vram_total")) {
                texts.push(t);
            }
        }
    }
    parse_amdgpu_vram(&texts)
}

pub fn detect(config: &Config) -> Hardware {
    if let Some(v) = config.hardware.vram_gb {
        return Hardware { vram_gb: Some(v) };
    }
    if cfg!(target_os = "linux") {
        if let Some(v) = amdgpu_vram_in(std::path::Path::new("/sys/class/drm")) {
            // an NVIDIA card next to an AMD iGPU is common on laptops: the bigger number is the one models run on
            let nvidia = nvidia_vram();
            return Hardware { vram_gb: Some(nvidia.map_or(v, |n| n.max(v))) };
        }
    }
    Hardware { vram_gb: nvidia_vram() }
}

fn nvidia_vram() -> Option<f32> {
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    out.as_deref().and_then(parse_nvidia_smi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amd_cards_report_bytes_and_the_biggest_wins() {
        let gib = |n: u64| (n * 1024 * 1024 * 1024).to_string();
        assert!((parse_amdgpu_vram(&[format!("{}\n", gib(16))]).unwrap() - 16.0).abs() < 0.01);
        assert!((parse_amdgpu_vram(&[gib(2), gib(12)]).unwrap() - 12.0).abs() < 0.01);
        assert_eq!(parse_amdgpu_vram(&["0\n".to_string(), "garbage".to_string()]), None);
        assert_eq!(parse_amdgpu_vram(&[]), None);
    }

    #[test]
    fn the_drm_folder_is_read_card_by_card() {
        let d = tempfile::tempdir().unwrap();
        for (card, bytes) in [("card0", 536870912u64), ("card1", 17163091968u64)] {
            std::fs::create_dir_all(d.path().join(card).join("device")).unwrap();
            std::fs::write(d.path().join(card).join("device/mem_info_vram_total"), format!("{bytes}\n")).unwrap();
        }
        std::fs::create_dir_all(d.path().join("card1-DP-1")).unwrap();
        std::fs::create_dir_all(d.path().join("renderD128")).unwrap();
        let v = amdgpu_vram_in(d.path()).unwrap();
        assert!((v - 15.98).abs() < 0.05, "{v}");
        assert_eq!(amdgpu_vram_in(&d.path().join("missing")), None);
    }

    #[test]
    fn picks_the_biggest_gpu_in_gib() {
        assert!((parse_nvidia_smi("12227\n").unwrap() - 11.94).abs() < 0.01);
        assert!((parse_nvidia_smi("8192\n24576\n").unwrap() - 24.0).abs() < 0.01);
        assert_eq!(parse_nvidia_smi("N/A"), None);
    }

    #[test]
    fn config_override_wins() {
        let mut c = Config::default();
        c.hardware.vram_gb = Some(16.0);
        assert_eq!(detect(&c).vram_gb, Some(16.0));
    }
}
