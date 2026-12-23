//! The resource readout (SIDEREA-259; Swift: `Monitor`, `ProcessUsage`): the CPU load and the memory of this process and the disk the
//! project lives on, on macOS, Windows and Linux. It samples only when the window asks for it, which is only while the readout is shown.
//! The math and the texts are the Swift ones (`ProcessUsage.cpuReading`, `isHigh`, `byteText`).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::Serialize;
use stack_stacking::{VolumeSpace, VolumeSpaceProviding};
use sysinfo::{DiskRefreshKind, Disks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};

/// Share of all cores at which the load counts as high (`ProcessUsage.highLoadFraction`).
pub const HIGH_LOAD_FRACTION: f64 = 0.9;

/// How a byte count is divided into units: memory counts in 1024s, files and disks in 1000s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteStyle {
    Memory,
    File,
}

/// "  7 %", " 50 %", "100 %": the load as a share of the whole machine in whole percent, three characters wide so the readout does not
/// jitter, capped at 100 (`ProcessUsage.cpuReading`). `None` where there is nothing to show.
pub fn cpu_reading(percent: Option<f64>, cores: usize) -> Option<String> {
    let percent = percent?;
    if !percent.is_finite() || percent < 0.0 || cores == 0 {
        return None;
    }
    let share = (percent / cores as f64).min(100.0).round();
    Some(format!("{share:>3} %"))
}

/// Whether the load keeps nearly every core busy (`ProcessUsage.isHigh`).
pub fn is_high(percent: Option<f64>, cores: usize) -> bool {
    match percent {
        Some(percent) if percent.is_finite() && cores > 0 => {
            percent >= HIGH_LOAD_FRACTION * cores as f64 * 100.0
        }
        _ => false,
    }
}

/// B, KB, MB, GB, TB: no decimals up to 1 KB and from 100 on, one decimal between (`ProcessUsage.byteText`, English decimal point).
pub fn byte_text(bytes: i64, style: ByteStyle) -> String {
    match style {
        ByteStyle::File => stack_stacking::stacking_space::file_byte_text(bytes),
        ByteStyle::Memory => {
            const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
            let mut value = bytes.max(0) as f64;
            let mut unit = 0;
            while value >= 1024.0 && unit < UNITS.len() - 1 {
                value /= 1024.0;
                unit += 1;
            }
            if unit == 0 {
                return format!("{} B", value as i64);
            }
            let tenths = |value: f64| (value * 10.0).round() / 10.0;
            if tenths(value) >= 1024.0 && unit < UNITS.len() - 1 {
                value = tenths(value) / 1024.0;
                unit += 1;
            }
            let decimals = usize::from(tenths(value) < 100.0);
            format!("{value:.decimals$} {}", UNITS[unit])
        }
    }
}

/// The disk a folder is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskReading {
    pub name: String,
    pub available_bytes: u64,
    pub total_bytes: u64,
}

/// One reading, in the numbers and texts the readout shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    /// Percent of one core; `None` until a second sample gives a time to divide by.
    pub cpu_percent: Option<f64>,
    pub cpu_text: Option<String>,
    pub is_high: bool,
    pub cores: usize,
    pub memory_bytes: Option<u64>,
    pub memory_text: Option<String>,
    pub disk: Option<DiskReading>,
    pub disk_text: Option<String>,
}

struct Sampler {
    system: System,
    disks: Disks,
    pid: Option<Pid>,
}

/// The sampler of the app. The first sample has no CPU load (it needs two readings); the next ones have.
pub struct Monitor {
    /// `None` on a system that cannot be asked; every reading is empty then.
    sampler: Mutex<Option<Sampler>>,
    cores: usize,
}

impl Default for Monitor {
    fn default() -> Monitor {
        Monitor::new()
    }
}

impl Monitor {
    pub fn new() -> Monitor {
        Monitor {
            sampler: Mutex::new(
                System::new()
                    .and_then(|system| {
                        Ok(Sampler {
                            system,
                            disks: Disks::new()?,
                            pid: sysinfo::get_current_pid().ok(),
                        })
                    })
                    .ok(),
            ),
            cores: std::thread::available_parallelism().map_or(1, usize::from),
        }
    }

    /// Reads the process and, when `folder` is given, the disk it is on.
    pub fn sample(&self, folder: Option<&Path>) -> Reading {
        let mut guard = self.sampler.lock().unwrap_or_else(PoisonError::into_inner);
        let mut cpu_percent = None;
        let mut memory_bytes = None;
        let sampler = guard.as_mut();
        if let Some(sampler) = sampler
            && let Some(pid) = sampler.pid
        {
            sampler.system.refresh_processes_specifics(
                ProcessesToUpdate::Some(&[pid]),
                true,
                ProcessRefreshKind::nothing().with_cpu().with_memory(),
            );
            if let Some(process) = sampler.system.process(pid) {
                memory_bytes = Some(process.memory());
                cpu_percent = Some(f64::from(process.cpu_usage()));
            }
        }
        let disk = folder.and_then(|folder| {
            let sampler = guard.as_mut()?;
            sampler
                .disks
                .refresh_specifics(true, DiskRefreshKind::nothing().with_storage());
            disk_of(&sampler.disks, folder)
        });
        // The first reading of a process has no load yet: sysinfo reports 0 then, which would read as an idle machine.
        let cpu_percent = cpu_percent.filter(|_| memory_bytes.is_some());
        Reading {
            cpu_text: cpu_reading(cpu_percent, self.cores),
            is_high: is_high(cpu_percent, self.cores),
            cpu_percent,
            cores: self.cores,
            memory_text: memory_bytes.map(|bytes| byte_text(bytes as i64, ByteStyle::Memory)),
            memory_bytes,
            disk_text: disk
                .as_ref()
                .map(|disk| byte_text(disk.available_bytes as i64, ByteStyle::File)),
            disk,
        }
    }
}

/// The disk whose mount point is the longest prefix of the folder; a folder that does not exist yet counts by its nearest existing
/// parent.
fn disk_of(disks: &Disks, folder: &Path) -> Option<DiskReading> {
    let existing = folder
        .ancestors()
        .find(|path| path.exists())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(folder));
    let resolved = without_verbatim_prefix(existing.canonicalize().unwrap_or(existing));
    disks
        .iter()
        .filter(|disk| resolved.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| DiskReading {
            name: disk.name().to_string_lossy().into_owned(),
            available_bytes: disk.available_space(),
            total_bytes: disk.total_space(),
        })
}

/// `canonicalize` on Windows returns a verbatim path (`\\?\C:\…`) that no mount point (`C:\`) is a prefix of: the plain form is
/// compared instead. A verbatim UNC path (`\\?\UNC\server\share`) stays as it is. Other systems never produce the prefix.
fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with(r"UNC\") => PathBuf::from(rest),
        _ => path,
    }
}

/// The free space of the disk a stack's working directory is on, for the checks before a run (`StackingSpace`).
pub struct SystemVolumes;

impl VolumeSpaceProviding for SystemVolumes {
    fn space(&self, path: &Path) -> Option<VolumeSpace> {
        let disks =
            Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
                .ok()?;
        let disk = disk_of(&disks, path)?;
        let name = (!disk.name.is_empty()).then_some(disk.name.as_str());
        Some(VolumeSpace::new(
            i64::try_from(disk.available_bytes).unwrap_or(i64::MAX),
            name,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_load_is_a_share_of_the_whole_machine_padded_to_three_characters() {
        assert_eq!(cpu_reading(Some(100.0), 4).as_deref(), Some(" 25 %"));
        assert_eq!(cpu_reading(Some(600.0), 12).as_deref(), Some(" 50 %"));
        assert_eq!(cpu_reading(Some(7.0), 1).as_deref(), Some("  7 %"));
        assert_eq!(cpu_reading(Some(1300.0), 4).as_deref(), Some("100 %"));
        assert_eq!(cpu_reading(None, 4), None);
        assert_eq!(cpu_reading(Some(-1.0), 4), None);
        assert_eq!(cpu_reading(Some(f64::NAN), 4), None);
        assert_eq!(cpu_reading(Some(10.0), 0), None);
    }

    #[test]
    fn the_load_is_high_from_ninety_percent_of_all_cores() {
        assert!(is_high(Some(360.0), 4));
        assert!(!is_high(Some(359.0), 4));
        assert!(!is_high(None, 4));
        assert!(!is_high(Some(900.0), 0));
    }

    #[test]
    fn memory_counts_in_1024_and_files_in_1000() {
        assert_eq!(byte_text(1_048_576, ByteStyle::Memory), "1.0 MB");
        assert_eq!(byte_text(1_000_000, ByteStyle::File), "1.0 MB");
        assert_eq!(byte_text(512, ByteStyle::Memory), "512 B");
        assert_eq!(byte_text(150 * 1024 * 1024, ByteStyle::Memory), "150 MB");
        assert_eq!(byte_text(-5, ByteStyle::Memory), "0 B");
        // Rounding can reach the next unit: 1023.97 KB reads 1.0 MB.
        assert_eq!(byte_text(1_048_550, ByteStyle::Memory), "1.0 MB");
    }

    #[test]
    fn a_verbatim_windows_path_is_compared_without_its_prefix() {
        assert_eq!(
            without_verbatim_prefix(PathBuf::from(r"\\?\C:\Users\me\Stack")),
            PathBuf::from(r"C:\Users\me\Stack")
        );
        assert_eq!(
            without_verbatim_prefix(PathBuf::from(r"\\?\UNC\server\share")),
            PathBuf::from(r"\\?\UNC\server\share")
        );
        assert_eq!(
            without_verbatim_prefix(PathBuf::from("/Volumes/Data/Stack")),
            PathBuf::from("/Volumes/Data/Stack")
        );
    }

    #[test]
    fn a_sample_reads_this_process_and_the_disk_of_a_folder() {
        let monitor = Monitor::new();
        let folder = std::env::temp_dir();
        let first = monitor.sample(Some(&folder));
        assert!(first.memory_bytes.is_some_and(|bytes| bytes > 0));
        assert!(first.cores >= 1);
        let disk = first.disk.expect("the disk of the temp folder is listed");
        assert!(disk.total_bytes >= disk.available_bytes);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let second = monitor.sample(None);
        assert!(second.cpu_percent.is_some());
        assert!(second.disk.is_none());
    }

    #[test]
    fn a_folder_that_does_not_exist_yet_counts_by_its_parent() {
        let disks =
            Disks::new_with_refreshed_list_specifics(DiskRefreshKind::nothing().with_storage())
                .expect("the disks can be listed");
        let folder = std::env::temp_dir().join("siderea-monitor-not-there/deeper");
        assert!(disk_of(&disks, &folder).is_some());
    }

    #[test]
    fn the_free_space_of_a_volume_is_what_the_checks_ask_for() {
        let space = SystemVolumes
            .space(&std::env::temp_dir())
            .expect("the temp folder is on a disk");
        assert!(space.available_bytes > 0);
    }
}
