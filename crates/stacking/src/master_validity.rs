//! The nights a master may be used for (Swift: `MasterValidity.swift`, SIDEREA-217): from one night to another, each end open
//! ("unlimited"). A night is the text `yyyy-MM-dd` of `CaptureTime::night_of`, so two of them compare as text. Darks and bias normally
//! hold for a camera without a limit and are ended when new ones are made; a flat holds as long as the optics stay as they are.

use crate::l10n::{tr, trf};
use serde_json::{Map, Value};

use crate::master_library::{MasterEntry, MasterKind};
use crate::time::{CaptureTime, TextStyle, Zone, is_night};

/// The nights a master is valid for (Swift: `MasterValidity`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MasterValidity {
    /// The first night the master is valid for; `None` is unlimited.
    pub from: Option<String>,
    /// The last night the master is valid for; `None` is unlimited.
    pub until: Option<String>,
}

impl MasterValidity {
    pub fn new(from: Option<&str>, until: Option<&str>) -> MasterValidity {
        MasterValidity {
            from: from.map(str::to_string),
            until: until.map(str::to_string),
        }
    }

    /// Swift: `MasterValidity.unlimited`.
    pub fn unlimited() -> MasterValidity {
        MasterValidity::default()
    }

    pub fn is_unlimited(&self) -> bool {
        self.from.is_none() && self.until.is_none()
    }

    /// Whether the master is valid for the night.
    pub fn contains_night(&self, night: &str) -> bool {
        self.from.as_deref().is_none_or(|from| from <= night)
            && self.until.as_deref().is_none_or(|until| night <= until)
    }

    /// What a master has until someone changes it: a dark and a bias are unlimited; a flat is valid from the night it was taken in on
    /// (`captured_night`; unlimited when its header names no date).
    pub fn standard(kind: MasterKind, captured_night: Option<&str>) -> MasterValidity {
        if kind == MasterKind::Flat {
            MasterValidity::new(captured_night, None)
        } else {
            MasterValidity::unlimited()
        }
    }

    /// Whether `text` is a night: `yyyy-MM-dd` with a month 1..=12 and a day that exists in that month.
    pub fn is_night(text: &str) -> bool {
        is_night(text)
    }

    /// This validity with an end that is not a night dropped (a hand-edited file), and `from` after `until` swapped back to order.
    pub fn normalized(&self) -> MasterValidity {
        let mut from = self.from.clone().filter(|night| is_night(night));
        let mut until = self.until.clone().filter(|night| is_night(night));
        if let (Some(first), Some(last)) = (&from, &until)
            && first > last
        {
            std::mem::swap(&mut from, &mut until);
        }
        MasterValidity { from, until }
    }

    /// "Valid from 20 Apr 2026 until 1 Jun 2026", "Valid from ...", "Valid until ..." or "Valid without limit". `style` shapes the dates
    /// (Swift passes the locale; the Rust core writes English only).
    pub fn summary(&self, style: TextStyle) -> String {
        let day = |night: &str| {
            CaptureTime::display_date_of_night_styled(night, style)
                .unwrap_or_else(|| night.to_string())
        };
        match (&self.from, &self.until) {
            (Some(first), Some(last)) => trf("Valid from %@ until %@", &[&day(first), &day(last)]),
            (Some(first), None) => trf("Valid from %@", &[&day(first)]),
            (None, Some(last)) => trf("Valid until %@", &[&day(last)]),
            (None, None) => tr("Valid without limit"),
        }
    }

    /// Swift's synthesized `Encodable`: an end that is not set is absent.
    pub fn to_json(&self) -> Value {
        let mut map = Map::new();
        if let Some(from) = &self.from {
            map.insert("from".into(), from.clone().into());
        }
        if let Some(until) = &self.until {
            map.insert("until".into(), until.clone().into());
        }
        Value::Object(map)
    }

    /// Swift's synthesized `Decodable`; `None` where it would throw (not an object, an end that is no string).
    pub fn from_json(value: &Value) -> Option<MasterValidity> {
        let object = value.as_object()?;
        let end = |key: &str| -> Option<Option<String>> {
            match object.get(key) {
                None | Some(Value::Null) => Some(None),
                Some(Value::String(text)) => Some(Some(text.clone())),
                Some(_) => None,
            }
        };
        Some(MasterValidity {
            from: end("from")?,
            until: end("until")?,
        })
    }
}

impl MasterEntry {
    /// The night the master's frames were taken in, read like the nights of frames: in `zone`, or in UTC for a master from camera RAW
    /// frames, whose DATE-OBS is the camera's wall clock. `None` when the header names no date.
    pub fn captured_night(&self, zone: &Zone) -> Option<String> {
        let utc = Zone::utc();
        let zone = if self.uses_camera_clock { &utc } else { zone };
        self.captured_at
            .map(|moment| CaptureTime::night_of(moment, zone))
    }

    /// What counts for the master: the validity the person set, else the standard of its kind ([`MasterValidity::standard`]).
    pub fn effective_validity(&self, zone: &Zone) -> MasterValidity {
        self.validity
            .clone()
            .unwrap_or_else(|| {
                MasterValidity::standard(self.kind, self.captured_night(zone).as_deref())
            })
            .normalized()
    }
}
