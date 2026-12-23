//! GraXpert (SIDEREA-250): where the program is, how it is started and where the exchange folder is. Swift: `GraXpertLocator` and the
//! start in the Swift app's `Tools`. The files themselves (sending the image, finding and adopting the result) are `ExternalToolHandoff` in
//! `stack-session`.
//!
//! The program is started with an argument list and never through a shell, so a file name cannot become a command. Where to look is
//! handed in (`Environment`, `FileProbe`) and the start goes through `Launcher`, so the tests find fake installations and never start
//! the real program.

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where people get the program when it is not installed.
pub const DOWNLOAD_URL: &str = "https://graxpert.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// The places a program may be installed in: the user's folders, the system's, and the folders of `PATH`.
#[derive(Debug, Clone, Default)]
pub struct Environment {
    pub home: PathBuf,
    /// Windows: `%LOCALAPPDATA%`, `%ProgramFiles%` and the like, in the order they are looked at.
    pub program_folders: Vec<PathBuf>,
    pub path_folders: Vec<PathBuf>,
}

impl Environment {
    pub fn from_process() -> Environment {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)
            .unwrap_or_default();
        let mut program_folders = Vec::new();
        for (variable, below) in [
            ("LOCALAPPDATA", "Programs"),
            ("ProgramFiles", ""),
            ("ProgramW6432", ""),
        ] {
            if let Some(base) = std::env::var_os(variable) {
                let base = PathBuf::from(base);
                program_folders.push(if below.is_empty() {
                    base
                } else {
                    base.join(below)
                });
            }
        }
        let path_folders = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        Environment {
            home,
            program_folders,
            path_folders,
        }
    }
}

/// What the locator asks of the file system.
pub trait FileProbe {
    fn exists(&self, path: &Path) -> bool;
    /// The names in a folder; empty when it cannot be read.
    fn names_in(&self, folder: &Path) -> Vec<String>;
}

pub struct RealFiles;

impl FileProbe for RealFiles {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn names_in(&self, folder: &Path) -> Vec<String> {
        std::fs::read_dir(folder)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// The program to start: on the Mac the `.app` bundle, elsewhere the executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located(pub PathBuf);

fn is_graxpert_name(name: &str, suffix: &str) -> bool {
    name.to_lowercase().starts_with("graxpert") && name.to_lowercase().ends_with(suffix)
}

/// Finds the program. A path the person chose in the settings wins when it exists; otherwise the usual places of the system are searched,
/// in a fixed order (a bundle in /Applications before one in ~/Applications; names sorted, so the result does not depend on the order the
/// folder lists them in).
pub fn locate(
    os: Os,
    configured: Option<&str>,
    environment: &Environment,
    files: &dyn FileProbe,
) -> Option<Located> {
    if let Some(chosen) = configured.map(str::trim).filter(|path| !path.is_empty()) {
        let chosen = PathBuf::from(chosen);
        if files.exists(&chosen) {
            return Some(Located(chosen));
        }
    }
    let sorted_matches = |folder: &Path, suffix: &str| -> Vec<PathBuf> {
        let names: BTreeSet<String> = files.names_in(folder).into_iter().collect();
        names
            .into_iter()
            .filter(|name| is_graxpert_name(name, suffix))
            .map(|name| folder.join(name))
            .collect()
    };
    match os {
        Os::Mac => [
            PathBuf::from("/Applications"),
            environment.home.join("Applications"),
        ]
        .iter()
        .find_map(|folder| sorted_matches(folder, ".app").into_iter().next())
        .map(Located),
        Os::Windows => environment
            .program_folders
            .iter()
            .flat_map(|base| [base.join("GraXpert"), base.clone()])
            .flat_map(|folder| {
                let direct = folder.join("GraXpert.exe");
                let mut found = Vec::new();
                if files.exists(&direct) {
                    found.push(direct);
                }
                found
            })
            .next()
            .map(Located),
        Os::Linux => {
            let on_path = environment
                .path_folders
                .iter()
                .map(|folder| folder.join("graxpert"))
                .find(|candidate| files.exists(candidate));
            let fixed = [
                environment.home.join(".local/bin/graxpert"),
                PathBuf::from("/opt/GraXpert/GraXpert"),
                PathBuf::from("/usr/local/bin/graxpert"),
            ]
            .into_iter()
            .find(|candidate| files.exists(candidate));
            let images = [
                environment.home.join("Applications"),
                environment.home.join("Downloads"),
            ]
            .iter()
            .find_map(|folder| sorted_matches(folder, ".appimage").into_iter().next());
            on_path.or(fixed).or(images).map(Located)
        }
    }
}

/// A program with its arguments: what is started, never a command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
}

/// How GraXpert is started with `image` as its first argument. On the Mac `open -n -a` starts a new instance of the bundle, so a
/// GraXpert that is already open gets a window of its own for this image.
pub fn launch_plan(os: Os, program: &Located, image: &Path) -> LaunchPlan {
    let image = image.to_string_lossy().into_owned();
    match os {
        Os::Mac => LaunchPlan {
            program: PathBuf::from("/usr/bin/open"),
            args: vec![
                "-n".to_owned(),
                "-a".to_owned(),
                program.0.to_string_lossy().into_owned(),
                "--args".to_owned(),
                image,
            ],
        },
        Os::Windows | Os::Linux => LaunchPlan {
            program: program.0.clone(),
            args: vec![image],
        },
    }
}

/// Starts a program. The real one runs a process; the tests use a recording one.
pub trait Launcher {
    fn launch(&self, plan: &LaunchPlan) -> io::Result<()>;
}

/// Starts the process without a shell and without waiting for it: GraXpert runs on its own and its output is not ours.
pub struct ProcessLauncher;

impl Launcher for ProcessLauncher {
    fn launch(&self, plan: &LaunchPlan) -> io::Result<()> {
        Command::new(&plan.program)
            .args(&plan.args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
    }
}

/// Where the images for GraXpert are exchanged: the folder chosen in the settings, else `cache/graxpert` of the open project, else a
/// folder in the system's temp folder.
pub fn exchange_folder(
    configured: Option<&str>,
    project_folder: Option<&Path>,
    temp: &Path,
) -> PathBuf {
    if let Some(chosen) = configured.map(str::trim).filter(|path| !path.is_empty()) {
        return PathBuf::from(chosen);
    }
    match project_folder {
        Some(folder) => folder.join("cache").join("graxpert"),
        None => temp.join("Siderea-GraXpert"),
    }
}
