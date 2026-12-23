//! The time zone the app reads a project in when its manifest names none (Swift: `TimeZone.current`). The core makes no system calls,
//! so the app asks the system once and hands the answer down; tests pass a zone of their own.

use stack_stacking::time::Zone;

/// The zone of an IANA identifier, UTC when it is unknown.
pub fn zone_named(identifier: &str) -> Zone {
    Zone::from_identifier(identifier).unwrap_or_else(Zone::utc)
}

/// The system's zone, UTC when the system names none or one the bundled database does not know.
pub fn system_zone() -> Zone {
    iana_time_zone::get_timezone()
        .map(|identifier| zone_named(&identifier))
        .unwrap_or_else(|_| Zone::utc())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_zone_is_utc() {
        assert_eq!(zone_named("Mars/Olympus_Mons"), Zone::utc());
        assert_eq!(zone_named(""), Zone::utc());
    }

    #[test]
    fn a_known_zone_is_kept() {
        assert_eq!(zone_named("Asia/Tokyo").identifier(), "Asia/Tokyo");
    }
}
