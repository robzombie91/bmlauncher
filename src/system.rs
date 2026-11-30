//! Hardware information.

use std::fs;
use std::process::Command;

pub struct System {
    pub cpu: String,
    pub gpu: String,
    pub nvidia: bool,
}

impl System {
    pub fn detect() -> Self {
        let cpu = fs::read_to_string("/proc/cpuinfo")
            .ok()
            .and_then(|info| {
                info.lines()
                    .find(|l| l.starts_with("model name"))
                    .and_then(|l| l.split_once(':'))
                    .map(|(_, name)| name.trim().to_uppercase())
            })
            .unwrap_or_else(|| "UNKNOWN".to_owned());

        let vendors: Vec<String> = fs::read_dir("/sys/class/drm")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| fs::read_to_string(e.path().join("device/vendor")).ok())
            .map(|v| v.trim().to_owned())
            .collect();
        let nvidia = vendors.iter().any(|v| v == "0x10de");

        Self {
            cpu,
            gpu: gpu_name(nvidia).unwrap_or_else(|| "UNKNOWN".to_owned()),
            nvidia,
        }
    }
}

/// Asks `lspci` for the graphics adapter, preferring the NVIDIA one on hybrid systems.
fn gpu_name(nvidia: bool) -> Option<String> {
    let output = Command::new("lspci").arg("-mm").output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    // 01:00.0 "VGA compatible controller" "Vendor" "Device" ...
    let adapters: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('"').collect();
            let class = fields.get(1)?;
            (class.contains("VGA") || class.contains("3D")).then(|| {
                format!(
                    "{} {}",
                    fields.get(3).unwrap_or(&""),
                    fields.get(5).unwrap_or(&"")
                )
            })
        })
        .map(|name| name.to_uppercase())
        .collect();
    adapters
        .iter()
        .find(|name| nvidia && name.contains("NVIDIA"))
        .or_else(|| adapters.first())
        .cloned()
}

/// Modes offered by the connected displays, smallest first, always including `current`.
pub fn resolutions(current: (u32, u32)) -> Vec<(u32, u32)> {
    let mut modes: Vec<(u32, u32)> = fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("modes")).ok())
        .flat_map(|text| {
            text.lines()
                .filter_map(|mode| {
                    let (w, h) = mode.split_once('x')?;
                    let h = h.trim_end_matches(|c: char| !c.is_ascii_digit());
                    Some((w.parse().ok()?, h.parse().ok()?))
                })
                .collect::<Vec<_>>()
        })
        .chain([current])
        .collect();
    modes.sort_unstable();
    modes.dedup();
    modes
}
