//! Swift: `ProjectLogs`. The `logs` folder of a project: one plain-text log per stacking run, named after the time it started.
//! The files are small and never read back by Siderea, only opened by the user.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::project_folder::ProjectFolder;
use crate::time::{CaptureTime, Moment};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectLogs {
    pub url: PathBuf,
}

impl ProjectFolder {
    /// The project's `logs` folder (Swift: `ProjectFolder.logs`).
    pub fn logs(&self) -> ProjectLogs {
        ProjectLogs::new(self.logs_url())
    }
}

impl ProjectLogs {
    pub fn new(url: impl Into<PathBuf>) -> ProjectLogs {
        ProjectLogs { url: url.into() }
    }

    /// Writes `text` as `stack-<yyyyMMdd-HHmmss>Z.log`, the time of the start in UTC (`CaptureTime::file_stamp`); a second run in
    /// the same second gets a number behind the time. Creates the folder if it is missing and returns the file.
    pub fn write(&self, text: &str, date: Moment) -> io::Result<PathBuf> {
        let target = self.reserve(date)?;
        self.replace(&target, text)?;
        Ok(target)
    }

    /// Creates the empty file of a run that is about to start, named like `write` names it, so the run can rewrite it as it goes
    /// (`replace`) and the name is taken for any run that starts in the same second.
    pub fn reserve(&self, date: Moment) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.url)?;
        let base = format!("stack-{}", CaptureTime::file_stamp(date));
        let mut number = 1;
        loop {
            let target = if number == 1 {
                self.url.join(format!("{base}.log"))
            } else {
                self.url.join(format!("{base}-{number}.log"))
            };
            // `create_new` fails if the name is taken, also when another run took it a moment ago.
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(_) => return Ok(target),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => number += 1,
                Err(error) => return Err(error),
            }
        }
    }

    /// Replaces the content of `file` atomically, so a reader never sees half a log.
    pub fn replace(&self, file: &Path, text: &str) -> io::Result<()> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let name = file
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let temporary = file.with_file_name(format!(
            ".{name}.{}-{}.tmp",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let result = (|| {
            let mut handle = fs::File::create(&temporary)?;
            handle.write_all(text.as_bytes())?;
            fs::rename(&temporary, file)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
}
