//! Paths read from a file that must not be opened blindly (Swift: `UntrustedPath` in SidereaCore).

/// Whether opening the path on Windows would reach for a server or a device: a UNC path (`\\host\share\x.fits`), an extended UNC
/// or a device path (`\\.\`, `\\?\UNC\`). Windows then sends the user's credentials (NTLM hash) to that server. A local extended
/// path (`\\?\C:\...`) is fine. Always false on other systems, where such a path is an ordinary one.
pub fn reaches_network_or_device(path: &str) -> bool {
    cfg!(windows) && reaches_network_or_device_on_windows(path)
}

/// The Windows rule of [`reaches_network_or_device`], independent of the system the code runs on (so it can be tested everywhere).
pub fn reaches_network_or_device_on_windows(path: &str) -> bool {
    let unified = path.replace('/', "\\");
    let Some(rest) = unified.strip_prefix("\\\\") else {
        return false;
    };
    // `\\?\C:\...` names a local drive.
    if let Some(after) = rest.strip_prefix("?\\") {
        let mut chars = after.chars();
        if chars.next().is_some() && chars.next() == Some(':') {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unc_and_device_paths_reach_out_on_windows() {
        for path in [
            r"\\server\share\x.fits",
            "//server/share/x.fits",
            r"\\.\COM1",
            r"\\?\UNC\server\share\x.fits",
        ] {
            assert!(reaches_network_or_device_on_windows(path), "{path}");
        }
    }

    #[test]
    fn local_paths_do_not() {
        for path in [
            r"C:\frames\x.fits",
            r"\\?\C:\frames\x.fits",
            "/frames/x.fits",
            "x.fits",
            "",
        ] {
            assert!(!reaches_network_or_device_on_windows(path), "{path}");
        }
    }

    #[test]
    fn everywhere_else_a_double_slash_is_an_ordinary_path() {
        if !cfg!(windows) {
            assert!(!reaches_network_or_device(r"\\server\share\x.fits"));
        }
    }
}
