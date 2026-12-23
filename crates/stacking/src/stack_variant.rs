//! Stack variants (Swift: `StackVariant.swift`, SIDEREA-159, SIDEREA-225). Often it is unclear which calibration frames fit the
//! lights (the flats of yesterday or the day before, another dark). Instead of setting the project up twice, a run stacks the same
//! lights with several variants of the calibration and the results are compared. A variant says, per cell of the calibration
//! matrix, what it takes instead of the project's assignment; everything it does not name it takes from the project. A variant
//! also chooses which sessions' lights it stacks (`StackVariant::light_sessions`), so one run can make a stack per night next to
//! the combined stack of the project.
//!
//! This module holds the model, its manifest block (`VariantEntry`, the optional `variants` of `project.siderea`) and the
//! `FrameProject` functions that are pure data. Left out, as in the ticket: adopting a variant (`StackVariantAdoption.swift`) and
//! what the dialog shows (`StackVariantCells.swift`, with `add_variants_per_session`); the plan of a
//! variant and the run belong to the pipeline.

use crate::l10n::trf;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use unicode_segmentation::UnicodeSegmentation;

use crate::calibration_sets::MasterSlot;
use crate::frame_project::FrameProject;
use crate::master_library::{MasterKind, MasterLibrary, MasterLibraryError};
use crate::master_matching::MasterFiles;
use crate::master_naming::MasterNaming;
use crate::project_masters::ProjectMasters;
use crate::sessions::CaptureScope;
use crate::stacking_session::StackingSession;

// MARK: - Uuid

/// A UUID the way Swift's `UUID` has it: written as 32 upper case hexadecimal digits in the groups `8-4-4-4-12`, read in either case,
/// equal when the digits are. The stack variants and the run that made a result are named by one (no `uuid` crate is needed for that).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Uuid(String);

impl Uuid {
    /// What `UUID(uuidString:)` accepts: `8-4-4-4-12` hexadecimal digits, in either case.
    pub fn parse(text: &str) -> Option<Uuid> {
        let groups: Vec<&str> = text.split('-').collect();
        let is_uuid = groups.len() == 5
            && groups.iter().zip([8, 4, 4, 4, 12]).all(|(group, length)| {
                group.len() == length && group.chars().all(|c| c.is_ascii_hexdigit())
            });
        is_uuid.then(|| Uuid(text.to_ascii_uppercase()))
    }

    /// A fresh random one (version 4 layout) from the standard library's randomly seeded hasher, so no random-number crate is needed.
    /// Unique in practice; a caller that needs a fixed id uses `parse`.
    pub fn generate() -> Uuid {
        use std::hash::{BuildHasher, Hasher};
        let state = std::collections::hash_map::RandomState::new();
        let mut bytes = [0u8; 16];
        for (index, chunk) in bytes.chunks_mut(8).enumerate() {
            let mut hasher = state.build_hasher();
            hasher.write_usize(index);
            hasher.write_u128(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| elapsed.as_nanos()),
            );
            chunk.copy_from_slice(&hasher.finish().to_le_bytes());
        }
        bytes[6] = bytes[6] & 0x0f | 0x40;
        bytes[8] = bytes[8] & 0x3f | 0x80;
        let hex: String = bytes.iter().map(|byte| format!("{byte:02X}")).collect();
        Uuid(format!(
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
        ))
    }

    /// Swift: `uuidString`, upper case.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl Serialize for Uuid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Uuid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Uuid, D::Error> {
        let text = String::deserialize(deserializer)?;
        Uuid::parse(&text).ok_or_else(|| D::Error::custom("not a UUID"))
    }
}

// MARK: - Slot and choice

/// A cell of the calibration matrix a variant can change: the kind, what tells the cells of that kind apart (the filter of a flat,
/// the exposure label of the lights a dark is for) and the session of the lights. Where `MasterSlot` names the master a light group
/// *takes*, this names the lights it is *for*, so the choice stays valid whatever the project assigns. Equal, hashed and ordered as
/// its `master_slot` (filters ignore case).
#[derive(Debug, Clone)]
pub struct VariantSlot {
    pub kind: MasterKind,
    /// The filter of a flat or the exposure label (`StackingSession::exposure_label`) of the lights a dark is for; `None` for a bias,
    /// and for lights that name neither.
    pub label: Option<String>,
    /// The `CaptureSession::id` of the lights; `None` for the lights of every session, which also is every light of a project that
    /// counts as one session. A cell of a session beats the choice for all sessions.
    pub session: Option<String>,
}

impl VariantSlot {
    /// A bias has no label.
    pub fn new(kind: MasterKind, label: Option<&str>, session: Option<&str>) -> VariantSlot {
        VariantSlot {
            kind,
            label: if kind == MasterKind::Bias {
                None
            } else {
                label.map(str::to_string)
            },
            session: session.map(str::to_string),
        }
    }

    /// The same cell as a master slot, for its title ("Flat CL · 20 Apr 2026") and its place in a list.
    pub fn master_slot(&self) -> MasterSlot {
        MasterSlot::new(self.kind, self.label.as_deref(), self.session.as_deref())
    }
}

impl PartialEq for VariantSlot {
    fn eq(&self, other: &Self) -> bool {
        self.master_slot() == other.master_slot()
    }
}

impl Eq for VariantSlot {}

impl std::hash::Hash for VariantSlot {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.master_slot().hash(state);
    }
}

impl PartialOrd for VariantSlot {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for VariantSlot {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.master_slot().cmp(&other.master_slot())
    }
}

/// What a variant does with one cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariantChoice {
    /// What the project assigns; the default. It is never stored: choosing it takes the cell out of the variant.
    Project,
    /// The calibration frames of another session (`None`: the frames of All Sessions): the set of `label` that is assigned to
    /// exactly that session. A `None` label is the one the cell has now (the flat's filter; for a dark the set nearest to the
    /// lights' exposure time).
    Frames {
        session: Option<String>,
        label: Option<String>,
    },
    /// A finished master of the project or the library, by the id a `MasterChoice::Accepted` carries (`project:` prefix for the
    /// project's own).
    Master(String),
    /// No master of this kind: the lights are calibrated without it (Swift: `.none`; not an `Option`).
    None,
}

// MARK: - Variant

/// A named set of deviations from the project's calibration that a run can stack along with it (Swift: `StackVariant`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackVariant {
    pub id: Uuid,
    pub name: String,
    /// A run stacks the project's own assignment and every variant that has this on; adopting a variant switches all of them off.
    pub stacks: bool,
    /// The cells that differ from the project. A cell that is not here is the project's (`VariantChoice::Project`).
    choices: BTreeMap<VariantSlot, VariantChoice>,
    /// The sessions (`CaptureSession::id`) whose lights the variant stacks (SIDEREA-225); `None` is the project's own: the lights of
    /// the sessions that are in the stack. A session the project leaves out ("Remove from Stack") can be chosen here, and one the
    /// project stacks can be left out. It combines with `choices`. The empty set is a variant without lights.
    light_sessions: Option<BTreeSet<String>>,
}

impl StackVariant {
    /// A variant with a fresh id, switched off, without deviations (Swift: `StackVariant(name:)`).
    pub fn new(name: impl Into<String>) -> StackVariant {
        StackVariant::from_parts(Uuid::generate(), name, false, BTreeMap::new(), None)
    }

    /// Swift: the memberwise `init(id:name:stacks:choices:lightSessions:)`. A choice of `VariantChoice::Project` is dropped.
    pub fn from_parts(
        id: Uuid,
        name: impl Into<String>,
        stacks: bool,
        choices: impl IntoIterator<Item = (VariantSlot, VariantChoice)>,
        light_sessions: Option<BTreeSet<String>>,
    ) -> StackVariant {
        StackVariant {
            id,
            name: name.into(),
            stacks,
            choices: choices
                .into_iter()
                .filter(|(_, choice)| *choice != VariantChoice::Project)
                .collect(),
            light_sessions,
        }
    }

    /// The cells that differ from the project, in the order of their slots.
    pub fn choices(&self) -> &BTreeMap<VariantSlot, VariantChoice> {
        &self.choices
    }

    /// What the variant does with this cell.
    pub fn choice(&self, slot: &VariantSlot) -> VariantChoice {
        self.choices
            .get(slot)
            .cloned()
            .unwrap_or(VariantChoice::Project)
    }

    /// Sets what the variant does with the cell; `Project` takes it out again.
    pub fn set_choice(&mut self, choice: VariantChoice, slot: VariantSlot) {
        if choice == VariantChoice::Project {
            self.choices.remove(&slot);
        } else {
            self.choices.insert(slot, choice);
        }
    }

    /// The sessions whose lights the variant stacks; `None` is the project's own.
    pub fn light_sessions(&self) -> Option<&BTreeSet<String>> {
        self.light_sessions.as_ref()
    }

    /// Chooses the sessions whose lights the variant stacks; `None` goes back to the project's.
    pub fn set_light_sessions(&mut self, sessions: Option<BTreeSet<String>>) {
        self.light_sessions = sessions;
    }

    /// The variant changes nothing (yet): a run would stack the project's assignment again.
    pub fn is_empty(&self) -> bool {
        self.choices.is_empty() && self.light_sessions.is_none()
    }

    /// The tag of its steps (`StackVariantInfo::tag`).
    pub fn tag(&self) -> String {
        self.info().tag()
    }

    /// The name as a part of a file name (`StackVariantInfo::file_slug`).
    pub fn file_slug(&self) -> String {
        self.info().file_slug()
    }

    pub fn info(&self) -> StackVariantInfo {
        StackVariantInfo {
            id: self.id.clone(),
            name: self.name.clone(),
        }
    }
}

/// Which variant a result is of (`StackedResult.variant`, the frame report record, `ProjectResults::variant_of`). The name is the one
/// the variant had when the result was made. Read from and written to the frame report's JSON as `{"id": ..., "name": ...}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackVariantInfo {
    pub id: Uuid,
    pub name: String,
}

impl StackVariantInfo {
    /// The part of the variant's id that names its steps ("v1a2b3c4d"): stable, a function of the id alone, so renaming the variant
    /// keeps its saved steps.
    pub fn tag(&self) -> String {
        let digits: String = self
            .id
            .as_str()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| *c != '-')
            .take(8)
            .collect();
        format!("v{digits}")
    }

    /// The name as a part of a file name ("Flats of 21 Apr" becomes "Flats-of-21-Apr"): no character a file name cannot hold, no
    /// whitespace, at most 40 bytes; the tag when nothing is left.
    pub fn file_slug(&self) -> String {
        // Whitespace and what a file name cannot hold (which `sanitized` writes as "-") become one "-" each run.
        let sanitized = MasterNaming::sanitized(&self.name, 40);
        let mut pieces: Vec<String> = Vec::new();
        let mut current = String::new();
        for character in sanitized.graphemes(true) {
            let is_separator =
                character == "-" || character.chars().next().is_some_and(char::is_whitespace);
            if is_separator {
                if !current.is_empty() {
                    pieces.push(std::mem::take(&mut current));
                }
            } else {
                current.push_str(character);
            }
        }
        if !current.is_empty() {
            pieces.push(current);
        }
        if pieces.is_empty() {
            self.tag()
        } else {
            pieces.join("-")
        }
    }
}

// MARK: - A variant with its masters

/// A variant with the files of its finished masters found, which is what a run takes (`StackingSettings::variants`). The lookup
/// needs the library and the project's masters folder, so the caller does it once when the run starts
/// (`FrameProject::variant_runs`).
#[derive(Debug, Clone, PartialEq)]
pub struct StackVariantRun {
    pub variant: StackVariant,
    /// The file of each cell whose choice is `Master`, where the master was found.
    pub masters: BTreeMap<VariantSlot, PathBuf>,
    /// The frames the variant stacks when it chooses its sessions (SIDEREA-225): the project's frames with the sessions it names
    /// stacked, which can include frames of a session the project leaves out (`FrameProject::variant_run`). `None`: the project's
    /// own.
    pub session: Option<StackingSession>,
}

impl StackVariantRun {
    /// A run of `variant` with no master files and the project's own frames (Swift: `StackVariantRun(variant:)`).
    pub fn new(variant: StackVariant) -> StackVariantRun {
        StackVariantRun {
            variant,
            masters: BTreeMap::new(),
            session: None,
        }
    }

    /// The cells whose master is gone (left the library, deleted from the project): a run takes the project's calibration there and
    /// says so. In the order of the slots.
    pub fn missing_masters(&self) -> Vec<VariantSlot> {
        self.variant
            .choices()
            .iter()
            .filter(|(slot, choice)| {
                matches!(choice, VariantChoice::Master(_)) && !self.masters.contains_key(*slot)
            })
            .map(|(slot, _)| slot.clone())
            .collect()
    }
}

// MARK: - FrameProject

impl FrameProject {
    /// The variants a run stacks along with the project: those that are switched on, with the files of their finished masters found.
    /// Errors with what reading the library errors with (Swift: `variantRuns(from:projectMasters:)`).
    pub fn variant_runs(
        &self,
        library: &MasterLibrary,
        project_masters: Option<&ProjectMasters>,
    ) -> Result<Vec<StackVariantRun>, MasterLibraryError> {
        let wanted: Vec<&StackVariant> = self
            .variants
            .iter()
            .filter(|variant| variant.stacks)
            .collect();
        if wanted.is_empty() {
            return Ok(Vec::new());
        }
        let files = MasterFiles::new(library, project_masters)?;
        Ok(wanted
            .into_iter()
            .map(|variant| {
                let mut found = BTreeMap::new();
                for (slot, choice) in variant.choices() {
                    if let VariantChoice::Master(id) = choice
                        && let Some(path) = files.url(slot.kind, id)
                    {
                        found.insert(slot.clone(), path);
                    }
                }
                self.variant_run(variant, found)
            })
            .collect())
    }

    /// The run of one variant: with the files of its finished masters and, where it chooses its sessions, the frames of those
    /// sessions.
    pub fn variant_run(
        &self,
        variant: &StackVariant,
        masters: BTreeMap<VariantSlot, PathBuf>,
    ) -> StackVariantRun {
        StackVariantRun {
            variant: variant.clone(),
            masters,
            session: variant
                .light_sessions()
                .map(|sessions| self.stacked_session_with_light_sessions(sessions)),
        }
    }

    /// Whether any variant is switched on.
    pub fn stacks_variants(&self) -> bool {
        self.variants.iter().any(|variant| variant.stacks)
    }

    /// Adds a variant (switched off, no deviations yet) and returns it. A name that is blank becomes "Variant 2" (the next number no
    /// variant has), so the list never holds two with the same default name. English only; the app translates the default
    /// (SIDEREA-252).
    pub fn add_variant(&mut self, name: &str) -> StackVariant {
        let trimmed = name.trim();
        let numbered = |number: usize| trf("Variant %lld", &[&number]);
        let mut number = self.variants.len() + 1;
        while self
            .variants
            .iter()
            .any(|variant| variant.name == numbered(number))
        {
            number += 1;
        }
        let variant = StackVariant::new(if trimmed.is_empty() {
            numbered(number)
        } else {
            trimmed.to_string()
        });
        self.variants.push(variant.clone());
        variant
    }
}

// MARK: - The manifest block

/// A stack variant as the manifest writes it (Swift: `ProjectFileContents.VariantEntry`). Only written when there is one; older
/// versions ignore the field. `stacks` is only written when on.
#[derive(Serialize, Deserialize)]
pub(crate) struct VariantEntry {
    id: String,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stacks: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    choices: Option<Vec<ChoiceEntry>>,
    /// The sessions whose lights the variant stacks (SIDEREA-225); absent for the project's own. An empty list is a variant without
    /// lights.
    #[serde(
        rename = "lightSessions",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    light_sessions: Option<Vec<String>>,
}

/// One deviation: the cell (`kind`, `set` = filter or exposure label, `session` of the lights) and what the variant takes there.
#[derive(Serialize, Deserialize)]
struct ChoiceEntry {
    kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    /// "frames", "master" or "none".
    source: String,
    /// `source` "frames": the session the frames are assigned to, "all" for All Sessions; the label of the set when it is not the
    /// cell's own. `source` "master": the master's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from: Option<String>,
    #[serde(rename = "fromSet", default, skip_serializing_if = "Option::is_none")]
    from_set: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    master: Option<String>,
}

impl VariantEntry {
    pub(crate) fn new(variant: &StackVariant) -> VariantEntry {
        let entries: Vec<ChoiceEntry> = variant
            .choices()
            .iter()
            .filter_map(|(slot, choice)| {
                let base = ChoiceEntry {
                    kind: slot.kind.raw_value().to_string(),
                    set: slot.label.clone(),
                    session: slot.session.clone(),
                    source: String::new(),
                    from: None,
                    from_set: None,
                    master: None,
                };
                match choice {
                    VariantChoice::Frames { session, label } => Some(ChoiceEntry {
                        source: "frames".to_string(),
                        from: Some(
                            session
                                .clone()
                                .unwrap_or_else(|| CaptureScope::ALL_VALUE.to_string()),
                        ),
                        from_set: label.clone(),
                        ..base
                    }),
                    VariantChoice::Master(id) => Some(ChoiceEntry {
                        source: "master".to_string(),
                        master: Some(id.clone()),
                        ..base
                    }),
                    VariantChoice::None => Some(ChoiceEntry {
                        source: "none".to_string(),
                        ..base
                    }),
                    VariantChoice::Project => None,
                }
            })
            .collect();
        VariantEntry {
            id: variant.id.as_str().to_string(),
            name: variant.name.clone(),
            stacks: variant.stacks.then_some(true),
            choices: (!entries.is_empty()).then_some(entries),
            light_sessions: variant
                .light_sessions()
                .map(|sessions| sessions.iter().cloned().collect()),
        }
    }

    /// The variant; `None` for an entry without a readable id. A choice of a kind or source this version does not know is dropped.
    pub(crate) fn variant(&self) -> Option<StackVariant> {
        let id = Uuid::parse(&self.id)?;
        let mut result = StackVariant::from_parts(
            id,
            self.name.clone(),
            self.stacks == Some(true),
            [],
            self.light_sessions
                .as_ref()
                .map(|sessions| sessions.iter().cloned().collect()),
        );
        for choice in self.choices.iter().flatten() {
            let Some(kind) = MasterKind::from_raw_value(&choice.kind) else {
                continue;
            };
            let slot = VariantSlot::new(kind, choice.set.as_deref(), choice.session.as_deref());
            match choice.source.as_str() {
                "frames" => {
                    let Some(from) = choice.from.as_deref().filter(|from| !from.is_empty()) else {
                        continue;
                    };
                    result.set_choice(
                        VariantChoice::Frames {
                            session: (from != CaptureScope::ALL_VALUE).then(|| from.to_string()),
                            label: choice.from_set.clone(),
                        },
                        slot,
                    );
                }
                "master" => {
                    let Some(master) = choice.master.as_deref().filter(|id| !id.is_empty()) else {
                        continue;
                    };
                    result.set_choice(VariantChoice::Master(master.to_string()), slot);
                }
                "none" => result.set_choice(VariantChoice::None, slot),
                _ => continue,
            }
        }
        Some(result)
    }
}
