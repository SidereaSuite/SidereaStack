//! How the record's values are written in JSON the way Swift's `Codable` writes them: groups and master kinds by their raw value,
//! dates as ISO 8601 text.

pub mod group {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::stacking_session::FrameGroup;

    pub fn serialize<S: Serializer>(group: &FrameGroup, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(group.raw_value())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<FrameGroup, D::Error> {
        let text = String::deserialize(deserializer)?;
        FrameGroup::from_raw_value(&text)
            .ok_or_else(|| D::Error::custom(format!("unknown frame group {text}")))
    }
}

pub mod kind {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::master_library::MasterKind;

    pub fn serialize<S: Serializer>(kind: &MasterKind, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(kind.raw_value())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<MasterKind, D::Error> {
        let text = String::deserialize(deserializer)?;
        MasterKind::from_raw_value(&text)
            .ok_or_else(|| D::Error::custom(format!("unknown master kind {text}")))
    }
}

pub mod date {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::master_library::{iso8601, parse_iso8601};
    use crate::time::Moment;

    pub fn serialize<S: Serializer>(moment: &Moment, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&iso8601(*moment))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Moment, D::Error> {
        let text = String::deserialize(deserializer)?;
        parse_iso8601(&text).ok_or_else(|| D::Error::custom(format!("not a date: {text}")))
    }
}

pub mod optional_date {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::master_library::{iso8601, parse_iso8601};
    use crate::time::Moment;

    pub fn serialize<S: Serializer>(
        moment: &Option<Moment>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match moment {
            Some(moment) => serializer.serialize_str(&iso8601(*moment)),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Moment>, D::Error> {
        let Some(text) = Option::<String>::deserialize(deserializer)? else {
            return Ok(None);
        };
        parse_iso8601(&text)
            .map(Some)
            .ok_or_else(|| D::Error::custom(format!("not a date: {text}")))
    }
}
