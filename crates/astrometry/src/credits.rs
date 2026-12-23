//! Swift: `CatalogCredits`. The credit lines for the catalogs the app ships, for the About text. The licence texts and URLs
//! are in `Resources/CATALOG-LICENSES.md` of the Swift target. Attributions, kept as an English and a German string next to
//! the sources they name.

/// The credits in English.
pub const CREDITS_EN: &str = "Star positions: Tycho-2 catalogue (Høg et al. 2000, A&A 355, L27), including its supplement of Hipparcos and Tycho-1 stars, provided by CDS, Strasbourg, from the ESA Hipparcos and Tycho mission.
Deep-sky objects: OpenNGC by Mattia Verga (https://github.com/mattiaverga/OpenNGC), licensed under CC BY-SA 4.0. Siderea's deep-sky catalog, which adds German names, is shared under the same licence.
Star names: IAU Catalog of Star Names, IAU Working Group on Star Names (WGSN), https://www.iau.org/public/themes/naming_stars/.
Constellation boundaries: IAU boundaries by Delporte (1930, Délimitation scientifique des constellations), as tabulated by Roman (1987, PASP 99, 695), provided by CDS, Strasbourg, catalogue VI/42.
Star colors: the Tycho-2 magnitudes BT and VT (Høg et al. 2000, as above), converted to effective temperatures with the colour-temperature relation of Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010 (A&A 512, A54).";

/// The credits in German.
pub const CREDITS_DE: &str = "Sternpositionen: Tycho-2-Katalog (Høg et al. 2000, A&A 355, L27), einschließlich seines Supplements mit Hipparcos- und Tycho-1-Sternen, bereitgestellt vom CDS, Straßburg, aus der ESA-Mission Hipparcos und Tycho.
Deep-Sky-Objekte: OpenNGC von Mattia Verga (https://github.com/mattiaverga/OpenNGC), lizenziert unter CC BY-SA 4.0. Sidereas Deep-Sky-Katalog, der deutsche Namen ergänzt, wird unter derselben Lizenz weitergegeben.
Sternnamen: IAU Catalog of Star Names, IAU Working Group on Star Names (WGSN), https://www.iau.org/public/themes/naming_stars/.
Sternbildgrenzen: IAU-Grenzen von Delporte (1930, Délimitation scientifique des constellations), tabelliert von Roman (1987, PASP 99, 695), bereitgestellt vom CDS, Straßburg, Katalog VI/42.
Sternfarben: die Tycho-2-Magnituden BT und VT (Høg et al. 2000, s. o.), umgerechnet in Effektivtemperaturen mit der Farbe-Temperatur-Relation von Casagrande, Ramírez, Meléndez, Bessell & Asplund 2010 (A&A 512, A54).";

/// The credits in the app's language: "de" gives the German text, every other language the English one.
pub fn credits(language_code: &str) -> &'static str {
    if language_code == "de" {
        CREDITS_DE
    } else {
        CREDITS_EN
    }
}
