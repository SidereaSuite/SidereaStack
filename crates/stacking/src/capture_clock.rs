//! The capture time of a frame as the lists order it and write it (Swift: `CaptureClock.swift`, SIDEREA-118). `FrameEntry::captured_at`
//! is the DATE-OBS reading: a UTC moment for FITS, the camera's wall clock read as if it were UTC for camera RAW. The two must not
//! be compared directly. Texts are English only (`TextStyle`; localization is SIDEREA-252).

use crate::frame_project::{FrameEntry, FrameProject};
use crate::sessions::CaptureScope;
use crate::stacking_session::FrameGroup;
use crate::time::{CaptureTime, Moment, OffsetMarking, TextStyle, Zone};

impl FrameProject {
    /// The mark behind the time of a camera RAW frame, which the frame report uses for the same thing.
    pub const CAMERA_CLOCK_MARK: &'static str = "\u{2020}";

    /// The zone the clock reading of a frame is written in: the project's for FITS, UTC for the camera clock of a RAW frame.
    pub fn clock_zone_of(&self, entry: &FrameEntry) -> Zone {
        if entry.uses_camera_clock {
            Zone::utc()
        } else {
            self.time_zone.clone()
        }
    }

    /// The moment frames are ordered by: the UTC moment of a FITS frame, and for a camera RAW frame its wall clock in the project's
    /// time zone (`CaptureTime::moment_of_clock`: in the hour that repeats when the clocks go back the earlier moment).
    /// `captured_at` stays the reading itself, which the night logic and the file's own header work with. `None` without a
    /// readable DATE-OBS.
    pub fn sort_moment_of(&self, entry: &FrameEntry) -> Option<Moment> {
        entry.captured_at.map(|captured| {
            if entry.uses_camera_clock {
                CaptureTime::moment_of_clock(captured, &self.time_zone)
            } else {
                captured
            }
        })
    }

    /// The time of a frame as the lists write it: "21:14"; "02:40 CEST" in the hour that repeats when the clocks go back, so the
    /// two 02:40 are told apart; the camera clock of a RAW frame carries the mark ("21:14 †"; its zone is not known, so it gets no
    /// offset). The frames of flats, darks and bias that belong to all sessions or to several have no night of their own to tell
    /// the day, so they carry their date ("20 Apr 2026 21:14"). `None` without a readable DATE-OBS (Swift:
    /// `captureText(of:scope:locale:)`; `style` stands for the locale).
    pub fn capture_text_of(
        &self,
        entry: &FrameEntry,
        scope: &CaptureScope,
        style: TextStyle,
    ) -> Option<String> {
        let captured_at = entry.captured_at?;
        let zone = self.clock_zone_of(entry);
        let marking = if entry.uses_camera_clock {
            OffsetMarking::Never
        } else {
            OffsetMarking::WhenAmbiguous
        };
        let clock = CaptureTime::clock_styled(captured_at, &zone, marking, style);
        let is_calibration = matches!(
            entry.group,
            FrameGroup::Flats | FrameGroup::Darks | FrameGroup::Bias
        );
        let mut text = if is_calibration && scope.single_session().is_none() {
            format!(
                "{} {clock}",
                CaptureTime::display_date_styled(captured_at, &zone, style)
            )
        } else {
            clock
        };
        if entry.uses_camera_clock {
            text.push(' ');
            text.push_str(Self::CAMERA_CLOCK_MARK);
        }
        Some(text)
    }

    /// The span of a session's lights, "21:14 – 03:40". When the span ends in, starts in or crosses the hour that repeats when the
    /// clocks go back, both ends carry their offset ("02:40 CEST – 02:10 CET"), else the clock alone would read backwards.
    /// `nights` are the dates of the two ends' nights; when they differ, each end is written with its date (Swift:
    /// `captureSpanText(from:to:nights:locale:)`).
    pub fn capture_span_text(
        &self,
        first: &FrameEntry,
        last: &FrameEntry,
        nights: Option<(&str, &str)>,
        style: TextStyle,
    ) -> Option<String> {
        let first_time = first.captured_at?;
        let last_time = last.captured_at?;
        let zoned: Vec<Moment> = [(first, first_time), (last, last_time)]
            .into_iter()
            .filter(|(entry, _)| !entry.uses_camera_clock)
            .map(|(_, time)| time)
            .collect();
        let crosses = zoned.len() == 2
            && self.time_zone.seconds_from_gmt(zoned[0])
                != self.time_zone.seconds_from_gmt(zoned[1]);
        let marks = crosses
            || zoned
                .iter()
                .any(|time| CaptureTime::is_ambiguous(*time, &self.time_zone));
        let text = |entry: &FrameEntry, time: Moment| -> String {
            let marking = if marks && !entry.uses_camera_clock {
                OffsetMarking::Always
            } else {
                OffsetMarking::Never
            };
            let clock = CaptureTime::clock_styled(time, &self.clock_zone_of(entry), marking, style);
            if entry.uses_camera_clock {
                format!("{clock} {}", Self::CAMERA_CLOCK_MARK)
            } else {
                clock
            }
        };
        let (from, to) = (text(first, first_time), text(last, last_time));
        if let Some((first_night, last_night)) = nights
            && first_night != last_night
        {
            return Some(format!("{first_night} {from} \u{2013} {last_night} {to}"));
        }
        Some(if from == to {
            from
        } else {
            format!("{from} \u{2013} {to}")
        })
    }
}
