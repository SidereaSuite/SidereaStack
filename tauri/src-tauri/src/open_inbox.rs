//! Files the system asks the app to open (SIDEREA-251): a double click or "Open With" in the Finder (`RunEvent::Opened`), and the paths on
//! the command line of Windows and Linux. A file can arrive while the window is still loading, so it waits here until the window asks.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
struct Inner {
    /// The window listens: what arrives now goes straight to it.
    ready: bool,
    pending: Vec<String>,
}

/// The paths that wait for the window, and whether it is ready for more.
#[derive(Default)]
pub struct OpenInbox {
    inner: Mutex<Inner>,
}

impl OpenInbox {
    /// A path arrived. Returns the paths to hand to the window now (all of them once it is ready), or nothing while they wait.
    pub fn push(&self, paths: Vec<String>) -> Vec<String> {
        if paths.is_empty() {
            return paths;
        }
        let mut inner = self.lock();
        if inner.ready {
            paths
        } else {
            inner.pending.extend(paths);
            Vec::new()
        }
    }

    /// The window listens from now on; returns what waited.
    pub fn take_pending(&self) -> Vec<String> {
        let mut inner = self.lock();
        inner.ready = true;
        std::mem::take(&mut inner.pending)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// The local paths of `file://` URLs, in order; any other URL is left out.
pub fn paths_of_urls(urls: &[tauri::Url]) -> Vec<String> {
    urls.iter()
        .filter_map(|url| url.to_file_path().ok())
        .map(|path: PathBuf| path.to_string_lossy().into_owned())
        .collect()
}

/// The files and folders named on the command line: the program name is left out, and so is whatever does not exist (the options, like the
/// `-psn_...` of an old Finder launch).
pub fn paths_of_args(args: impl IntoIterator<Item = String>) -> Vec<String> {
    args.into_iter()
        .skip(1)
        .filter(|argument| Path::new(argument).exists())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn a_file_that_arrives_before_the_window_is_ready_waits() {
        let inbox = OpenInbox::default();
        assert!(inbox.push(text(&["/a.fits"])).is_empty());
        assert!(inbox.push(text(&["/b.fits", "/c.fits"])).is_empty());
        assert_eq!(
            inbox.take_pending(),
            text(&["/a.fits", "/b.fits", "/c.fits"])
        );
    }

    #[test]
    fn what_was_taken_is_not_given_twice() {
        let inbox = OpenInbox::default();
        inbox.push(text(&["/a.fits"]));
        assert_eq!(inbox.take_pending().len(), 1);
        assert!(inbox.take_pending().is_empty());
    }

    #[test]
    fn a_file_that_arrives_once_the_window_is_ready_goes_straight_through() {
        let inbox = OpenInbox::default();
        inbox.take_pending();
        assert_eq!(inbox.push(text(&["/a.fits"])), text(&["/a.fits"]));
        assert!(inbox.take_pending().is_empty());
    }

    #[test]
    fn nothing_pushed_is_nothing_to_hand_over() {
        let inbox = OpenInbox::default();
        inbox.take_pending();
        assert!(inbox.push(Vec::new()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn file_urls_become_paths_and_other_urls_are_left_out() {
        let urls = [
            tauri::Url::parse("file:///Users/me/M%2031.fits").unwrap(),
            tauri::Url::parse("https://example.org/a.fits").unwrap(),
            tauri::Url::parse("file:///tmp/Session.sidereasession/").unwrap(),
        ];
        assert_eq!(
            paths_of_urls(&urls),
            text(&["/Users/me/M 31.fits", "/tmp/Session.sidereasession/"])
        );
    }

    // A Windows file URL names a drive; the path comes back with backslashes.
    #[cfg(windows)]
    #[test]
    fn file_urls_become_paths_and_other_urls_are_left_out() {
        let urls = [
            tauri::Url::parse("file:///C:/Users/me/M%2031.fits").unwrap(),
            tauri::Url::parse("https://example.org/a.fits").unwrap(),
            tauri::Url::parse("file:///D:/Session.sidereasession").unwrap(),
        ];
        assert_eq!(
            paths_of_urls(&urls),
            text(&[r"C:\Users\me\M 31.fits", r"D:\Session.sidereasession"])
        );
    }

    #[test]
    fn the_command_line_gives_the_files_that_exist() {
        let folder = std::env::temp_dir().join(format!("siderea-inbox-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("m31.fits");
        std::fs::write(&file, b"x").unwrap();
        // The program itself exists too, but it is no file to open.
        let args = vec![
            folder.to_string_lossy().into_owned(),
            "-psn_0_12345".to_owned(),
            "--debug".to_owned(),
            file.to_string_lossy().into_owned(),
            folder.join("missing.fits").to_string_lossy().into_owned(),
        ];
        assert_eq!(
            paths_of_args(args),
            vec![file.to_string_lossy().into_owned()]
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
