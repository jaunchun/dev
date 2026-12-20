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

pub fn detect(config: &Config) -> Hardware {
    if let Some(v) = config.hardware.vram_gb {
        return Hardware { vram_gb: Some(v) };
    }
    let out = Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    Hardware { vram_gb: out.as_deref().and_then(parse_nvidia_smi) }
}

#[cfg(test)]
mod tests {
    use super::*;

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
