//! How the masters a run builds are named (Swift: `MasterNaming.swift`): the name of the master's slot (typed by the user, else the day
//! its frames were captured), then the kind ("Dark 180 s"). The same text names the file in the project's `masters` folder and the
//! master in the library.
//!
//! `library_name`, `master_title` and `saved_file_name` are Swift's `StackingPipeline.libraryName/masterTitle/savedFileName`: the
//! naming rules live here so the project masters, the library and the pipeline (SIDEREA-247) word a master the same way.

use std::collections::BTreeMap;
use std::path::Path;

use stack_core::FrameType;
use stack_io::FitsReader;
use unicode_segmentation::UnicodeSegmentation;

use crate::calibration_sets::MasterSlot;
use crate::master_library::MasterKind;
use crate::session_calibration::SessionMap;
use crate::stacking_session::{SessionFrame, StackingSession};
use crate::time::{CaptureTime, Moment, Zone};

/// The naming rules of masters (Swift: `enum MasterNaming`).
pub struct MasterNaming;

impl MasterNaming {
    /// The most bytes a file name holds: 255, counted in UTF-8 (APFS and ext4; a German umlaut takes two bytes, an emoji four).
    pub const MAX_FILE_NAME_BYTES: usize = 255;

    /// The most bytes of a master's whole file name without its `.fits` extension, so the extension still fits.
    pub const MAX_FILE_STEM_BYTES: usize = Self::MAX_FILE_NAME_BYTES - ".fits".len();

    /// The most bytes `sanitized` keeps unless told otherwise: a name, a set or a session as one part of a file or folder name.
    pub const MAX_BYTES: usize = 200;

    /// What sits between the typed name and the kind: "2026-04-20 – Dark 180 s".
    pub const SEPARATOR: &'static str = " – ";

    /// Whether a file name cannot hold the character (a user-perceived one): one of the forbidden ones or a control character
    /// (Swift: `FileNameText.isForbidden`).
    pub fn is_forbidden(character: &str) -> bool {
        matches!(
            character,
            "/" | ":" | "\\" | "*" | "?" | "\"" | "<" | ">" | "|"
        ) || character.chars().any(char::is_control)
    }

    /// The text as a part of a file name that every platform accepts: forbidden and control characters become "-", a line break
    /// becomes a space (several in a row one), surrounding whitespace and leading dots (which would hide the file) go, and the rest is
    /// cut to `limit` UTF-8 bytes (a file system counts bytes, not characters), never inside a character and without a blank left at
    /// the cut. Blanks the user typed stay as they are. Empty when nothing is left (Swift: `FileNameText.sanitized`).
    pub fn sanitized(text: &str, limit: usize) -> String {
        let mut replaced = String::new();
        let mut previous_was_line_break = false;
        for character in text.graphemes(true) {
            if is_newline(character) {
                if !previous_was_line_break {
                    replaced.push(' ');
                }
                previous_was_line_break = true;
            } else {
                previous_was_line_break = false;
                replaced.push_str(if Self::is_forbidden(character) {
                    "-"
                } else {
                    character
                });
            }
        }
        // Leading blanks and dots go together, so ". ." leaves nothing rather than a dot behind a blank.
        let mut kept = String::new();
        let mut leading = true;
        for character in replaced.graphemes(true) {
            if leading
                && (character == "." || character.chars().next().is_some_and(char::is_whitespace))
            {
                continue;
            }
            leading = false;
            if kept.len() + character.len() > limit {
                break;
            }
            kept.push_str(character);
        }
        let trimmed = kept.trim().to_string();
        if cfg!(windows) {
            windows_safe(&trimmed)
        } else {
            trimmed
        }
    }

    /// `sanitized` with the default limit of [`MasterNaming::MAX_BYTES`].
    pub fn sanitized_default(text: &str) -> String {
        Self::sanitized(text, Self::MAX_BYTES)
    }

    /// The typed name as far as it fits in front of the master's kind: `<prefix> – <title>` plus the extension has to stay within
    /// `MAX_FILE_NAME_BYTES`, so only the name gives way, never the kind, the filter or the session at the end. Empty when the name
    /// is nothing but forbidden leftovers, or when the title alone takes all the room.
    pub fn fitted_prefix(prefix: &str, title: &str) -> String {
        let used = Self::file_title(title).len() + Self::SEPARATOR.len();
        match Self::MAX_FILE_STEM_BYTES.checked_sub(used) {
            Some(room) if room > 0 => Self::sanitized(prefix, room),
            _ => String::new(),
        }
    }

    /// The kind with its filter or exposure and session as it goes into a file name: sanitized and, if even that is more than a file
    /// name holds, cut at its end.
    pub fn file_title(title: &str) -> String {
        Self::sanitized(title, Self::MAX_FILE_STEM_BYTES)
    }

    // MARK: Names of built masters (Swift: StackingPipeline)

    /// "Dark 180 s", "Flat CL · 2026-04-20": the kind, then what tells masters of that kind apart and the session (a label, see
    /// `library_name`). The one place that words a master's name (Swift: `StackingPipeline.masterTitle`).
    pub fn master_title(
        kind: MasterKind,
        exposure_time: Option<f64>,
        filter: Option<&str>,
        session: Option<&str>,
    ) -> String {
        let mut title = kind.name().to_string();
        match kind {
            MasterKind::Bias => {}
            MasterKind::Dark => {
                if let Some(exposure) = exposure_time {
                    title.push(' ');
                    title.push_str(&StackingSession::exposure_text(exposure));
                }
            }
            MasterKind::Flat => {
                if let Some(filter) = filter.filter(|filter| !filter.is_empty()) {
                    title.push(' ');
                    title.push_str(filter);
                }
            }
        }
        if let Some(session) = session.filter(|session| !session.is_empty()) {
            title.push_str(SessionMap::SEPARATOR);
            title.push_str(session);
        }
        title
    }

    /// "<prefix> – Dark 180 s": the kind, then what tells masters of that kind apart (a dark's exposure time, a flat's filter), after
    /// the prefix if there is one. The master of a session ends with the `session` text: "Flat CL · 2026-04-20"; for several sessions
    /// it is their labels sorted and joined with "+". `None` if the file's header cannot be read or the file is no bias, dark or flat
    /// (Swift: `StackingPipeline.libraryName`; the numbers are the ones of a key, a point).
    pub fn library_name(
        master: &Path,
        prefix: Option<&str>,
        session: Option<&str>,
    ) -> Option<String> {
        let metadata = FitsReader.read_info(master).ok()?.metadata;
        let kind = match metadata.frame_type {
            Some(FrameType::Bias) => MasterKind::Bias,
            Some(FrameType::Dark) => MasterKind::Dark,
            Some(FrameType::Flat) => MasterKind::Flat,
            _ => return None,
        };
        let title = Self::master_title(
            kind,
            metadata.exposure_time,
            metadata.filter.as_deref(),
            session,
        );
        let prefix = Self::fitted_prefix(prefix.unwrap_or(""), &title);
        Some(if prefix.is_empty() {
            title
        } else {
            format!("{prefix}{}{title}", Self::SEPARATOR)
        })
    }

    /// The file name of a built master in the project's `masters` folder: "<name> – Dark 180 s.fits", the same text as its library
    /// name. Without a name (or one that is nothing but forbidden characters' leftovers) the master keeps its fixed
    /// `master-<kind>.fits`. The name is cut to what leaves the kind, the filter and the session room within 255 bytes. `session` is
    /// the session's label (`CaptureSession::file_label`). Swift: `StackingPipeline.savedFileName`.
    pub fn saved_file_name(master: &Path, name: Option<&str>, session: Option<&str>) -> String {
        let name = Self::sanitized(name.unwrap_or(""), Self::MAX_FILE_STEM_BYTES);
        if !name.is_empty()
            && let Some(title) = Self::library_name(master, Some(&name), session)
        {
            return format!("{}.fits", Self::file_title(&title));
        }
        master
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

impl StackingSession {
    /// The night ("yyyy-MM-dd" of the evening) the frames of one master slot were captured in: the night of the earliest DATE-OBS among the
    /// frames of its set — the bias frames, the darks of that exposure time, the flats of that filter (compared ignoring case) — of the
    /// slot's session, so two nights' flats each name their own night. It is read like the session label in the same file name:
    /// in the project's zone for FITS, in UTC for camera RAW, whose DATE-OBS is the camera's wall clock. `None` if the set has no
    /// frame with a readable date. This is the name a master gets when the user typed none.
    pub fn master_capture_date(&self, slot: &MasterSlot) -> Option<String> {
        let frames = self.master_source_frames(slot);
        let (frame, moment) = Self::earliest_dated(&frames, &self.time_zone)?;
        let utc = Zone::utc();
        let zone = if StackingSession::uses_camera_clock(&frame.url) {
            &utc
        } else {
            &self.time_zone
        };
        Some(CaptureTime::night_of(moment, zone))
    }

    /// The frames a master of this slot is built from: the bias frames, the darks of that exposure time, the flats of that filter
    /// (compared ignoring case), of the slot's session.
    pub fn master_source_frames(&self, slot: &MasterSlot) -> Vec<SessionFrame> {
        let sets = self.frame_sets();
        let found = match slot.kind {
            MasterKind::Bias => sets
                .bias_sets
                .into_iter()
                .find(|set| set.session() == slot.session),
            MasterKind::Dark => sets
                .darks
                .into_iter()
                .find(|set| set.label == slot.label && set.session() == slot.session),
            MasterKind::Flat => sets.flats.into_iter().find(|set| {
                StackingSession::same_filter(set.label.as_deref(), slot.label.as_deref())
                    && set.session() == slot.session
            }),
        };
        found.map(|set| set.frames).unwrap_or_default()
    }

    /// The frame captured first and its moment as `CaptureTime::parse` reads it, among the frames whose DATE-OBS can be read; `None` if
    /// there is none. The frames are compared by when they were really taken (`instant_of`), so a set of FITS and camera RAW frames is
    /// ordered on one scale. Of equal instants the first frame wins.
    fn earliest_dated(frames: &[SessionFrame], zone: &Zone) -> Option<(SessionFrame, Moment)> {
        let mut best: Option<(&SessionFrame, Moment, Moment)> = None;
        for frame in frames {
            let Some(parsed) = frame
                .info
                .metadata
                .date_obs
                .as_deref()
                .and_then(CaptureTime::parse)
            else {
                continue;
            };
            let instant = Self::instant_of(&frame.url, parsed, zone);
            if best.is_none_or(|(_, _, earliest)| instant < earliest) {
                best = Some((frame, parsed, instant));
            }
        }
        best.map(|(frame, parsed, _)| (frame.clone(), parsed))
    }

    /// When a frame was really taken, from its DATE-OBS as `CaptureTime::parse` reads it. A FITS DATE-OBS is UTC and stays; a camera
    /// RAW one is the camera's wall clock, which `parse` took for UTC, so it is moved by the project zone's offset
    /// (`CaptureTime::moment_of_clock`). Ordering by this is ordering by the local clock the frame list shows.
    pub fn instant_of(url: &Path, parsed: Moment, zone: &Zone) -> Moment {
        if StackingSession::uses_camera_clock(url) {
            CaptureTime::moment_of_clock(parsed, zone)
        } else {
            parsed
        }
    }

    /// Whether the frame captured first among these is camera RAW, so a master made from them carries the camera's wall clock in its
    /// DATE-OBS. False if no frame has a readable date.
    pub fn earliest_frame_uses_camera_clock(frames: &[SessionFrame], zone: &Zone) -> bool {
        Self::earliest_dated(frames, zone)
            .is_some_and(|(frame, _)| StackingSession::uses_camera_clock(&frame.url))
    }

    /// The DATE-OBS text of the frame captured first among these, picked by the same rule as `earliest_frame_uses_camera_clock`, so a
    /// master's DATE-OBS and its `TIMESYS` always describe the same frame. `None` if no frame has a readable date.
    pub fn earliest_date_obs(frames: &[SessionFrame], zone: &Zone) -> Option<String> {
        Self::earliest_dated(frames, zone)?.0.info.metadata.date_obs
    }

    /// The name of each of these slots' masters, ready for the pipeline's built master names: what the user typed for the slot in
    /// `overrides` if that is more than blanks (or dots), else the slot's capture date (`master_capture_date`). A slot with neither
    /// has no entry and keeps the fixed file name.
    pub fn built_master_names(
        &self,
        slots: &[MasterSlot],
        overrides: &BTreeMap<MasterSlot, String>,
    ) -> BTreeMap<MasterSlot, String> {
        let mut names = BTreeMap::new();
        for slot in slots {
            let typed = overrides.get(slot).map_or("", |text| text.trim());
            // Dots alone sanitize to nothing and would leave a master with no name at all: the capture date takes their place.
            if !MasterNaming::sanitized_default(typed).is_empty() {
                names.insert(slot.clone(), typed.to_string());
            } else if let Some(date) = self.master_capture_date(slot) {
                names.insert(slot.clone(), date);
            }
        }
        names
    }
}

/// What Swift's `Character.isNewline` accepts.
fn is_newline(character: &str) -> bool {
    matches!(
        character,
        "\n" | "\r" | "\r\n" | "\u{b}" | "\u{c}" | "\u{85}" | "\u{2028}" | "\u{2029}"
    )
}

/// Windows refuses a name that ends in a dot or a blank and the device names (`CON`, `NUL.fits`, `COM1`...): the dots and blanks go, a
/// device name gets a `-` after its first part. Only used on Windows; macOS accepts both (Swift: `FileNameText.windowsSafe`).
#[cfg_attr(not(windows), allow(dead_code))]
fn windows_safe(name: &str) -> String {
    let result =
        name.trim_end_matches(|character: char| character == '.' || character.is_whitespace());
    let base = result.split('.').next().unwrap_or("");
    let upper = base.to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
        || (1..=9).any(|number| upper == format!("COM{number}") || upper == format!("LPT{number}"));
    if reserved {
        format!("{base}-{}", &result[base.len()..])
    } else {
        result.to_string()
    }
}
