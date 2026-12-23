//! What the Frames step's Project Masters and Master Library pages list (Swift: `MasterListing.swift`). Pure, so every UI lists the
//! same.

use crate::l10n::{tr, trf};
use std::collections::BTreeMap;

use crate::calibration_sets::MasterSlot;
use crate::frame_listing::FrameListing;
use crate::master_library::{MasterEntry, MasterKind};
use crate::master_matching::MasterChoice;
use crate::master_validity::MasterValidity;
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::time::{CaptureTime, TextStyle, Zone};

/// One master as the Project Masters and Master Library pages list it: the entry, the two text lines under its name and whether the
/// open project uses it. The lines leave out what the header does not say instead of showing dashes (Swift: `MasterListRow`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterListRow {
    pub entry: MasterEntry,
    /// "180 s · g120 · −10.1 °C": exposure time, gain, sensor temperature.
    pub values: String,
    /// "Ha · ASI2600MC · 30 frames · Night of 20 Apr 2026": filter, camera, source frames, capture night (else "Created 20 Apr 2026").
    pub details: String,
    /// The project accepted exactly this master for one of its slots (`FrameProject::master_choices`).
    pub is_used_by_project: bool,
    /// The nights the master is valid for: what the person set, else the standard of its kind (SIDEREA-217).
    pub validity: MasterValidity,
    /// "Valid without limit", "Valid from 20 Apr 2026": `validity` in words.
    pub validity_text: String,
}

impl MasterListRow {
    pub fn id(&self) -> &str {
        &self.entry.id
    }
}

/// The masters of one kind, in the order of the list they come from (project or library) (Swift: `MasterListSection`).
#[derive(Debug, Clone, PartialEq)]
pub struct MasterListSection {
    pub kind: MasterKind,
    pub rows: Vec<MasterListRow>,
}

impl MasterListSection {
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// The group name the Frames step uses for this kind ("Bias", "Darks", "Flats").
    pub fn title(&self) -> String {
        match self.kind {
            MasterKind::Bias => FrameGroup::Bias.title(),
            MasterKind::Dark => FrameGroup::Darks.title(),
            MasterKind::Flat => FrameGroup::Flats.title(),
        }
    }
}

/// What the Frames step's Project Masters and Master Library pages list (Swift: `enum MasterListing`).
pub struct MasterListing;

impl MasterListing {
    /// Sections in bias, dark, flat order; a kind without masters has none. `time_zone` is the project's zone
    /// (`FrameProject::time_zone`): it decides which night a capture date falls in, except for a master from camera RAW frames
    /// (`MasterEntry::uses_camera_clock`), which is read in UTC, and in which zone the creation day is. `style` shapes the date text
    /// (Swift passes a locale). A capture date (`MasterEntry::captured_at`) wins and is shown as the night it belongs to, the one the
    /// master's name carries too; without one the creation day is shown, labelled as such.
    pub fn sections(
        masters: &[MasterEntry],
        choices: &BTreeMap<MasterSlot, MasterChoice>,
        time_zone: &Zone,
        style: TextStyle,
    ) -> Vec<MasterListSection> {
        MasterKind::ALL
            .into_iter()
            .filter_map(|kind| {
                let rows: Vec<MasterListRow> = masters
                    .iter()
                    .filter(|entry| entry.kind == kind)
                    .map(|entry| {
                        let validity = entry.effective_validity(time_zone);
                        MasterListRow {
                            entry: entry.clone(),
                            values: Self::values_of(entry),
                            details: Self::details_of(entry, time_zone, style),
                            is_used_by_project: entry.is_accepted_in(choices),
                            validity_text: validity.summary(style),
                            validity,
                        }
                    })
                    .collect();
                (!rows.is_empty()).then_some(MasterListSection { kind, rows })
            })
            .collect()
    }

    fn values_of(entry: &MasterEntry) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(exposure) = entry.exposure_time {
            parts.push(StackingSession::exposure_text(exposure));
        }
        if let Some(gain) = entry.gain {
            parts.push(format!("g{}", StackingSession::gain_text(gain)));
        }
        if let Some(temperature) = entry.temperature {
            parts.push(FrameListing::temperature_text(temperature));
        }
        parts.join(" · ")
    }

    /// The capture night ("Night of 20 Apr 2026") when the header says when the frames were taken, else the day the master was built
    /// ("Created 9 Sep 2001"), so the date never leaves open which of the two it is. The night is read like the nights of the frames:
    /// in the project's zone, or in UTC for a master from camera RAW frames, whose DATE-OBS is the camera's wall clock.
    fn date_text_of(entry: &MasterEntry, zone: &Zone, style: TextStyle) -> String {
        if let Some(captured) = entry.captured_at {
            let utc = Zone::utc();
            let night =
                CaptureTime::night_of(captured, if entry.uses_camera_clock { &utc } else { zone });
            let day = CaptureTime::display_date_of_night_styled(&night, style).unwrap_or(night);
            return trf("Night of %@", &[&day]);
        }
        trf(
            "Created %@",
            &[&CaptureTime::display_date_styled(
                entry.created_at,
                zone,
                style,
            )],
        )
    }

    fn details_of(entry: &MasterEntry, zone: &Zone, style: TextStyle) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(filter) = &entry.filter {
            parts.push(filter.clone());
        }
        if let Some(camera) = &entry.camera {
            parts.push(camera.clone());
        }
        if let Some(count) = entry.source_frame_count {
            parts.push(if count == 1 {
                tr("1 frame")
            } else {
                trf("%lld frames", &[&count])
            });
        }
        parts.push(Self::date_text_of(entry, zone, style));
        parts.join(" · ")
    }
}

impl MasterEntry {
    /// Whether the project (its `FrameProject::master_choices`) uses exactly this master for one of its slots.
    pub fn is_accepted_in(&self, choices: &BTreeMap<MasterSlot, MasterChoice>) -> bool {
        choices.iter().any(|(slot, choice)| {
            slot.kind == self.kind && *choice == MasterChoice::Accepted(self.id.clone())
        })
    }
}
