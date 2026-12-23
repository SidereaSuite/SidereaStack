//! SIDEREA-245: tests of the catalog build tool's source adapters (`ImporterTests` and `Tycho2ColorSourceTests` of the Swift
//! package). The rows are real rows of the sources.

use std::collections::HashMap;
use std::path::PathBuf;

use stack_astrometry::importers::{
    GaiaCsvSource, IauStarNamesImport, NeutralCsvSource, OpenNgcImport, StarImportError,
    Tycho2ColorLineResult, Tycho2ColorSource, Tycho2Layout, Tycho2LineResult, Tycho2Source,
};
use stack_astrometry::{
    CatalogCoordinate, CatalogError, CatalogStar, DeepSkyCatalog, DeepSkyType, StarColorCatalog,
    StarColorCatalogInfo, encode_star_color_catalog,
};

mod rows {
    pub const MAIN: &str = "0001 00008 1| |  2.31750494|  2.23184345|  -16.3|   -9.0| 68| 73| 1.7| 1.8|1958.89|1951.94| 4|1.0|1.0|0.9|1.0|12.146|0.158|12.146|0.223|999| |         |  2.31754222|  2.23186444|1.67|1.54| 88.0|100.8| |-0.2";
    /// BT - VT = 1.818: a red star.
    pub const RED: &str = "0001 00013 1| |  1.12558209|  2.26739400|   27.7|   -0.5|  9| 12| 1.2| 1.2|1990.76|1989.25| 8|1.0|0.8|1.0|0.7|10.488|0.038| 8.670|0.015|999|T|         |  1.12551889|  2.26739556|1.81|1.52|  9.3| 12.7| |-0.2";
    /// Flag X: no mean position, only the observed one.
    pub const NO_MEAN_POSITION: &str = "0001 00041 1|X|            |            |       |       |   |   |    |    |       |       |  |   |   |   |   |13.035|0.320|12.235|0.220|999| |         |  1.80874194|  2.31573611|1.75|1.77|112.2|148.2| | 0.0";
    /// BT but no VT.
    pub const ONLY_BT: &str = "0077 00412 1| |  64.92261166|  3.76889045|   23.5|   -6.6| 95|106| 2.7| 2.7|1969.49|1961.52| 2|   |   |   |   |11.690|0.132|      |     |999| |         | 64.92255667|  3.76890611|1.62|1.44|111.5|133.6| |-0.1";
    pub const SUPPLEMENT_TYCHO1: &str = "0002 00580 1|T|003.03708871|+01.57351477|       |       | 42.9| 39.5|     |     | |11.688|0.122|11.171|0.121|999|T|       ";
    /// Sirius: Hipparcos position at epoch 1991.25 with its large proper motion.
    pub const SIRIUS: &str = "5949 02777 1|H|101.28854105|-16.71314306| -546.0|-1223.1|  1.2|  1.0|  1.3|  1.2|H|      |     |-1.088|0.002|999| | 32349 ";
    /// Hipparcos rows of the supplement carry VT but no BT.
    pub const SUPPLEMENT_HIPPARCOS: &str = "0002 01127 2|H|004.36837051|+00.31948829|  -32.1|   -9.1| 13.6|  8.3|  8.2|  5.0|H|      |     |10.279|0.041| 75| |  1397B";

    pub fn only_vt() -> String {
        MAIN.replace("|12.146|0.158|12.146|0.223|", "|      |     |12.146|0.223|")
    }
}

fn star(result: Tycho2LineResult) -> CatalogStar {
    match result {
        Tycho2LineResult::Star(star) => star,
        other => panic!("not parsed: {other:?}"),
    }
}

fn color_star(result: Tycho2ColorLineResult) -> stack_astrometry::StarColor {
    match result {
        Tycho2ColorLineResult::Star(star) => star,
        other => panic!("not parsed: {other:?}"),
    }
}

// MARK: Tycho-2 stars

#[test]
fn main_catalog_uses_the_mean_position_and_the_v_formula() {
    let star_ = star(Tycho2Source::parse_line(rows::MAIN, Tycho2Layout::Main));
    assert_eq!(star_.ra_degrees, 2.31750494);
    assert_eq!(star_.dec_degrees, 2.23184345);
    assert!((star_.magnitude - 12.146).abs() < 1e-9); // BT == VT, so V == VT
    // BT - VT = 1.0 gives V = VT - 0.09
    let redder = rows::MAIN.replace("|12.146|0.158|12.146|", "|13.146|0.158|12.146|");
    let red = star(Tycho2Source::parse_line(&redder, Tycho2Layout::Main));
    assert!((red.magnitude - (12.146 - 0.090)).abs() < 1e-9);
}

#[test]
fn a_missing_mean_position_falls_back_to_the_observed_one() {
    let star_ = star(Tycho2Source::parse_line(
        rows::NO_MEAN_POSITION,
        Tycho2Layout::Main,
    ));
    assert_eq!(star_.ra_degrees, 1.80874194);
    assert_eq!(star_.dec_degrees, 2.31573611);
}

#[test]
fn a_star_without_vt_has_no_usable_magnitude() {
    assert_eq!(
        Tycho2Source::parse_line(rows::ONLY_BT, Tycho2Layout::Main),
        Tycho2LineResult::NoMagnitude
    );
}

#[test]
fn the_supplement_reads_position_and_vt() {
    let tycho1 = star(Tycho2Source::parse_line(
        rows::SUPPLEMENT_TYCHO1,
        Tycho2Layout::Supplement,
    ));
    let hipparcos = star(Tycho2Source::parse_line(
        rows::SUPPLEMENT_HIPPARCOS,
        Tycho2Layout::Supplement,
    ));
    // No proper motion: position kept.
    assert!(tycho1.ra_degrees == 3.03708871 && tycho1.dec_degrees == 1.57351477);
    assert!((tycho1.magnitude - (11.171 - 0.090 * (11.688 - 11.171))).abs() < 1e-9);
    // 8.75 years of proper motion (-32.1, -9.1 mas/yr) from epoch 1991.25 to J2000.
    assert!((hipparcos.dec_degrees - (0.31948829 - 9.1 * 8.75 / 3_600_000.0)).abs() < 1e-9);
    assert!(
        (hipparcos.ra_degrees
            - (4.36837051 - 32.1 * 8.75 / 3_600_000.0 / (0.3194f64).to_radians().cos()))
        .abs()
            < 1e-8
    );
    assert!((hipparcos.magnitude - 10.279).abs() < 1e-9); // no BT: VT alone
}

#[test]
fn a_hipparcos_supplement_row_is_moved_to_j2000() {
    let sirius = star(Tycho2Source::parse_line(
        rows::SIRIUS,
        Tycho2Layout::Supplement,
    ));
    // The IAU star list gives Sirius at 101.287155, -16.716116 (J2000).
    assert!((sirius.ra_degrees - 101.287155).abs() < 2e-6);
    assert!((sirius.dec_degrees - -16.716116).abs() < 2e-6);
    assert_eq!(sirius.magnitude, -1.088);
}

#[test]
fn garbage_is_malformed() {
    assert_eq!(
        Tycho2Source::parse_line("not a tycho line", Tycho2Layout::Main),
        Tycho2LineResult::Malformed
    );
}

// MARK: CSV sources

#[test]
fn neutral_csv_applies_the_magnitude_limit() {
    let result = NeutralCsvSource::parse(
        "# comment\nra_deg,dec_deg,mag\n10.5,-20.25,8.1\n11,12,13.5\n300,x,4\n20,30,\n",
        10.0,
    )
    .unwrap();
    assert_eq!(
        result.stars,
        vec![CatalogStar {
            ra_degrees: 10.5,
            dec_degrees: -20.25,
            magnitude: 8.1
        }]
    );
    assert_eq!(
        (
            result.skipped_too_faint,
            result.skipped_no_position,
            result.skipped_no_magnitude
        ),
        (1, 1, 1)
    );
}

#[test]
fn neutral_csv_needs_its_columns() {
    assert!(matches!(
        NeutralCsvSource::parse("a,b,c\n1,2,3\n", 10.0),
        Err(StarImportError::MissingColumn(_))
    ));
}

#[test]
fn gaia_csv_from_the_archive() {
    // The six brightest Gaia DR3 sources with G < 3.5, as the TAP service returns them.
    let csv = "ra,dec,phot_g_mean_mag
193.50817846782095,55.959784778923755,1.731607
332.05907779469464,-46.96161734131188,1.7732803
206.8843267438112,49.313201807217496,1.881019
95.74037353106223,22.51309871600816,1.8813683
10.12724197930297,56.53718879378639,1.9425238
69.1893185844083,-62.07749050901024,1.9587749
";
    let result = GaiaCsvSource::parse(csv, 1.9).unwrap();
    assert_eq!(result.stars.len(), 4);
    assert_eq!(result.info.epoch, 2016.0);
    assert!((result.stars[0].ra_degrees - 193.50817846782095).abs() < 1e-12);
}

// MARK: Deep-sky import

const NGC: &str = "Name;Type;RA;Dec;Const;MajAx;MinAx;PosAng;B-Mag;V-Mag;M;Common names
NGC1976;HII;05:35:16.48;-05:23:22.8;Ori;90.0;60.0;;;4.0;042;Great Orion Nebula,Orion Nebula
NGC0224;G;00:42:44.35;+41:16:08.6;And;177.83;69.66;35;4.36;3.44;031;Andromeda Galaxy
IC0434;HII;05:41:00.0;-02:27:00;Ori;60;10;90;;;;
NGC0001;G;00:07:15.84;+27:42:29.1;Peg;1.6;1.0;112;13.69;;;
NGC0002;Dup;00:07:17.00;+27:41:00.0;Peg;;;;;;;
NGC0003;NonEx;;;Psc;;;;;;;
NGC0004;*;00:08:00.0;+10:00:00;Psc;;;;;;;
IC0005;SNR;01:00:00.0;-00:30:00.0;Cet;;;;12.5;;;
";
const ADDENDUM: &str = "Name;Type;RA;Dec;Const;MajAx;MinAx;PosAng;B-Mag;V-Mag;M;Common names
M040;**;12:22:16.1;+58:05:04;UMa;;;;;8.00;040;
Mel022;OCl;03:47:28.6;+24:06:19;Tau;150.00;150.00;90;;1.20;045;Pleiades
NGC0001;G;00:00:00.0;+00:00:00;Peg;;;;;;;
";

#[test]
fn messier_42_is_ngc_1976_with_a_german_name() {
    let german = OpenNgcImport::parse_german_names(
        "# comment\nM 42;Orionnebel\nM 31;Andromedagalaxie\nM 45;Plejaden\nXYZ 1;Nirgends\n",
    );
    let result = OpenNgcImport::import_objects(&[NGC, ADDENDUM], &german);
    let catalog = DeepSkyCatalog::new(result.objects.clone(), OpenNgcImport::source_info());

    let m42 = catalog.object_named("M 42").expect("M 42");
    assert_eq!(m42.designation, "NGC 1976");
    assert_eq!(m42.messier, Some(42));
    assert_eq!(m42.kind, DeepSkyType::EmissionNebula);
    assert_eq!(m42.german_name.as_deref(), Some("Orionnebel"));
    assert_eq!(m42.english_name.as_deref(), Some("Great Orion Nebula"));
    assert!((m42.ra_degrees - (5.0 + 35.0 / 60.0 + 16.48 / 3600.0) * 15.0).abs() < 1e-4);
    assert!((m42.dec_degrees - -(5.0 + 23.0 / 60.0 + 22.8 / 3600.0)).abs() < 1e-4);
    assert!(m42.major_axis_arcmin == Some(90.0) && m42.minor_axis_arcmin == Some(60.0));
    assert_eq!(m42.display_name("de"), "Orionnebel");
    assert_eq!(m42.display_name("en"), "Great Orion Nebula");
    assert_eq!(
        catalog.object_named("ngc1976").unwrap().designation,
        "NGC 1976"
    );

    assert_eq!(
        catalog.object_named("M 31").unwrap().position_angle_degrees,
        Some(35.0)
    );
    assert_eq!(catalog.object_named("M 31").unwrap().magnitude, Some(3.44)); // V preferred over B
    assert_eq!(catalog.object_named("M 45").unwrap().designation, "Mel 22");
    // No name at all: the designation.
    assert_eq!(
        catalog.object_named("IC 434").unwrap().display_name("de"),
        "IC 434"
    );
    assert_eq!(result.unmatched_german_names, vec!["XYZ 1".to_string()]);
}

#[test]
fn rows_that_are_not_objects_are_dropped() {
    let result = OpenNgcImport::import_objects(&[NGC, ADDENDUM], &[]);
    let names: Vec<&str> = result
        .objects
        .iter()
        .map(|o| o.designation.as_str())
        .collect();
    // Dup, NonEx, plain star
    assert!(!names.contains(&"NGC 2") && !names.contains(&"NGC 3") && !names.contains(&"NGC 4"));
    // The addendum row of the same name is a repeat.
    assert_eq!(names.iter().filter(|n| **n == "NGC 1").count(), 1);
    // The Messier double star M 40 is kept.
    assert!(
        result
            .objects
            .iter()
            .any(|o| o.messier == Some(40) && o.kind == DeepSkyType::Other)
    );
}

#[test]
fn cone_query_and_json_round_trip() {
    let result = OpenNgcImport::import_objects(&[NGC, ADDENDUM], &[]);
    let catalog = DeepSkyCatalog::new(result.objects, OpenNgcImport::source_info());
    let again = DeepSkyCatalog::from_bytes(&catalog.encoded()).unwrap();
    let designations = |c: &DeepSkyCatalog| {
        let mut d: Vec<String> = c.objects.iter().map(|o| o.designation.clone()).collect();
        d.sort();
        d
    };
    assert_eq!(designations(&again), designations(&catalog));
    assert_eq!(again.info, catalog.info);

    let orion = CatalogCoordinate::new(83.8, -5.4);
    let names = |radius: f64| {
        let mut found: Vec<String> = again
            .objects_in_cone(orion, radius)
            .iter()
            .map(|o| o.designation.clone())
            .collect();
        found.sort();
        found
    };
    assert_eq!(names(1.0), vec!["NGC 1976"]);
    assert_eq!(names(5.0), vec!["IC 434", "NGC 1976"]);
}

#[test]
fn json_with_another_version_is_refused() {
    assert_eq!(
        DeepSkyCatalog::from_bytes(br#"{"formatVersion":9,"source":{},"items":[]}"#).unwrap_err(),
        CatalogError::UnsupportedVersion {
            found: 9,
            supported: 1
        }
    );
    assert_eq!(
        DeepSkyCatalog::from_bytes(b"nope").unwrap_err(),
        CatalogError::NotACatalog
    );
}

#[test]
fn designations_are_spaced_without_leading_zeros() {
    use stack_astrometry::importers::openngc::designation_from;
    assert_eq!(designation_from("NGC0224"), "NGC 224");
    assert_eq!(designation_from("IC1396"), "IC 1396");
    assert_eq!(designation_from("NGC0598A"), "NGC 598A");
    assert_eq!(designation_from("ESO056-115"), "ESO 56-115");
}

// MARK: IAU star names

#[test]
fn iau_names_designations_and_positions() {
    // Real lines of IAU-CSN.txt.
    let text = "# comment
$ another comment
Sirius            Sirius            HR 2491      alf   α     CMa A    06451-1643 -1.45  V  32349  48915 101.287155 -16.716116 2016-06-30 
Mebsuta           Mebsuta           HR 2473      eps   ε     Gem      06439+2508  3.06  V  32246  48329 100.983026  25.131127 2016-07-20 
Alcor             Alcor             HR 5062      80    80    UMa Ca   13239+5456  3.99  V  65477 116842 201.306403  54.987954 2016-06-30 *
Absolutno         Absolutno         XO-5         _     _     Lyn _    _          11.95  G      _      _ 116.716506  39.094572 2019-12-17 
Geminga           Geminga           PSR B0633+17 _     _     Gem _    _              _  _      _      _  98.475638  17.770253 2022-04-04 
";
    let german = HashMap::from([("Sirius".to_string(), "Sirius-Stern".to_string())]);
    let result = IauStarNamesImport::import_stars(text, &german);
    let names: Vec<&str> = result.stars.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["Sirius", "Mebsuta", "Alcor", "Absolutno"]);
    assert_eq!(result.skipped_lines, 1); // the pulsar has no magnitude
    let sirius = &result.stars[0];
    assert_eq!(sirius.designation.as_deref(), Some("α CMa"));
    assert_eq!(sirius.constellation, "CMa");
    assert_eq!(sirius.hipparcos, Some(32349));
    assert_eq!(sirius.catalog_id.as_deref(), Some("HR 2491"));
    assert!(
        sirius.ra_degrees == 101.287155
            && sirius.dec_degrees == -16.716116
            && sirius.magnitude == -1.45
    );
    assert_eq!(sirius.display_name("de"), "Sirius-Stern");
    assert_eq!(sirius.display_name("en"), "Sirius");
    assert_eq!(result.stars[1].designation.as_deref(), Some("ε Gem")); // blank component column
    assert_eq!(result.stars[2].designation.as_deref(), Some("80 UMa")); // Flamsteed number
    assert!(result.stars[3].designation.is_none() && result.stars[3].hipparcos.is_none());
}

// MARK: Tycho-2 colors

#[test]
fn a_main_row_gives_position_v_magnitude_and_bt_minus_vt() {
    let red = color_star(Tycho2ColorSource::parse_line(rows::RED, Tycho2Layout::Main));
    assert!(red.ra_degrees == 1.12558209 && red.dec_degrees == 2.26739400);
    assert!((red.color - (10.488 - 8.670)).abs() < 1e-9);
    assert!((red.magnitude - (8.670 - 0.090 * (10.488 - 8.670))).abs() < 1e-9);

    let flat = color_star(Tycho2ColorSource::parse_line(
        rows::MAIN,
        Tycho2Layout::Main,
    ));
    assert!(flat.color == 0.0 && (flat.magnitude - 12.146).abs() < 1e-9);
}

#[test]
fn the_color_magnitude_is_the_one_the_star_catalog_has_for_the_same_row() {
    for (line, layout) in [
        (rows::MAIN, Tycho2Layout::Main),
        (rows::RED, Tycho2Layout::Main),
        (rows::SUPPLEMENT_TYCHO1, Tycho2Layout::Supplement),
    ] {
        let colored = color_star(Tycho2ColorSource::parse_line(line, layout));
        let plain = star(Tycho2Source::parse_line(line, layout));
        assert!(colored.ra_degrees == plain.ra_degrees && colored.dec_degrees == plain.dec_degrees);
        assert_eq!(colored.magnitude, plain.magnitude);
    }
    let tycho1 = color_star(Tycho2ColorSource::parse_line(
        rows::SUPPLEMENT_TYCHO1,
        Tycho2Layout::Supplement,
    ));
    assert!((tycho1.color - (11.688 - 11.171)).abs() < 1e-9);
}

#[test]
fn a_star_without_bt_or_vt_has_no_color() {
    assert_eq!(
        Tycho2ColorSource::parse_line(rows::ONLY_BT, Tycho2Layout::Main),
        Tycho2ColorLineResult::NoColor
    );
    assert_eq!(
        Tycho2ColorSource::parse_line(&rows::only_vt(), Tycho2Layout::Main),
        Tycho2ColorLineResult::NoColor
    );
    assert_eq!(
        Tycho2ColorSource::parse_line(rows::SUPPLEMENT_HIPPARCOS, Tycho2Layout::Supplement),
        Tycho2ColorLineResult::NoColor
    );
}

#[test]
fn color_positions_follow_the_star_adapter() {
    let observed = color_star(Tycho2ColorSource::parse_line(
        rows::NO_MEAN_POSITION,
        Tycho2Layout::Main,
    ));
    assert!(observed.ra_degrees == 1.80874194 && observed.dec_degrees == 2.31573611); // flag X: the observed position
    // A Tycho-1 row of the supplement has no proper motion and keeps its position.
    let tycho1 = color_star(Tycho2ColorSource::parse_line(
        rows::SUPPLEMENT_TYCHO1,
        Tycho2Layout::Supplement,
    ));
    assert!(tycho1.ra_degrees == 3.03708871 && tycho1.dec_degrees == 1.57351477);
    // A Hipparcos row is moved from 1991.25 to J2000 with its proper motion: give it a BT, the rest of the row is unchanged.
    let with_bt =
        rows::SUPPLEMENT_HIPPARCOS.replace("|H|      |     |10.279|", "|H|10.500|0.040|10.279|");
    let hipparcos = color_star(Tycho2ColorSource::parse_line(
        &with_bt,
        Tycho2Layout::Supplement,
    ));
    assert!((hipparcos.dec_degrees - (0.31948829 - 9.1 * 8.75 / 3_600_000.0)).abs() < 1e-9);
    assert!(
        (hipparcos.ra_degrees
            - (4.36837051 - 32.1 * 8.75 / 3_600_000.0 / (0.3194f64).to_radians().cos()))
        .abs()
            < 1e-8
    );
    assert!((hipparcos.color - 0.221).abs() < 1e-9);
}

#[test]
fn garbage_is_malformed_and_an_empty_position_is_not() {
    assert_eq!(
        Tycho2ColorSource::parse_line("not a tycho line", Tycho2Layout::Main),
        Tycho2ColorLineResult::Malformed
    );
    let nowhere = rows::NO_MEAN_POSITION
        .replace("|  1.80874194|  2.31573611|", "|            |            |");
    assert_eq!(
        Tycho2ColorSource::parse_line(&nowhere, Tycho2Layout::Main),
        Tycho2ColorLineResult::NoPosition
    );
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("stack-astrometry-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_reads_both_files_counts_what_it_drops_and_applies_the_limit() {
    let directory = scratch_dir("tycho2-colors");
    let catalog = [
        rows::MAIN,
        rows::RED,
        rows::ONLY_BT,
        rows::NO_MEAN_POSITION,
        "garbage",
    ]
    .join("\n")
        + "\n";
    let supplement = [rows::SUPPLEMENT_TYCHO1, rows::SUPPLEMENT_HIPPARCOS].join("\n") + "\n";
    std::fs::write(directory.join("catalog.dat"), catalog).unwrap();
    std::fs::write(directory.join("suppl_1.dat"), supplement).unwrap();

    let result = Tycho2ColorSource::load(&directory, 12.0).unwrap();
    assert_eq!(result.rows_read, 7);
    // V: main 12.146 (too faint), red 8.5, no mean position row 12.235 - 0.090 * 0.8 = 12.163 (too faint), Tycho-1 11.12.
    assert!(result.stars.len() == 2 && result.skipped_too_faint == 2);
    assert!(result.skipped_no_color == 2 && result.skipped_no_position == 1);
    let mut colors: Vec<f64> = result.stars.iter().map(|s| s.color).collect();
    colors.sort_by(f64::total_cmp);
    let mut expected = vec![11.688 - 11.171, 10.488 - 8.670];
    expected.sort_by(f64::total_cmp);
    assert_eq!(colors, expected);
    assert_eq!(result.info.source_name, "Tycho-2");
    assert_eq!(result.info.color_name, "BT-VT");
    assert!(result.info.epoch == 2000.0 && result.info.magnitude_limit == 12.0);

    // The folder needs catalog.dat; suppl_1.dat is optional.
    std::fs::remove_file(directory.join("suppl_1.dat")).unwrap();
    assert_eq!(
        Tycho2ColorSource::load(&directory, 12.0)
            .unwrap()
            .stars
            .len(),
        1
    );
    std::fs::remove_file(directory.join("catalog.dat")).unwrap();
    assert!(matches!(
        Tycho2ColorSource::load(&directory, 12.0),
        Err(StarImportError::MissingFile(_))
    ));
    let _ = std::fs::remove_dir_all(&directory);
}

#[test]
fn the_result_can_be_written_and_read_back() {
    let red = color_star(Tycho2ColorSource::parse_line(rows::RED, Tycho2Layout::Main));
    let info = StarColorCatalogInfo::tycho2(11.0);
    let catalog = StarColorCatalog::from_bytes(&encode_star_color_catalog(&[red], &info)).unwrap();
    assert!(catalog.info == info && catalog.count == 1);
    let back = catalog.stars_in_cone(red.coordinate(), 0.01);
    let back = back.first().expect("the star");
    assert!(
        (back.color - red.color).abs() < 0.0006 && (back.magnitude - red.magnitude).abs() < 0.0006
    );
}
