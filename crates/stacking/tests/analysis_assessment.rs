//! Swift: `FrameAssessmentTests` (SIDEREA-254). How a light compares with the others of its group: the reasons, their words and
//! order, the score and the reference frame. Texts are English; the German and the locale-dependent number of the Swift tests
//! belong to SIDEREA-252.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use stack_core::ImageMetadata;
use stack_stacking::{
    AnalysisMetric, AnalysisReason, FrameAssessment, FrameInfo, FrameMetrics, SessionFrame,
    StackingSession,
};

fn url(name: &str) -> PathBuf {
    PathBuf::from(format!("/frames/{name}.fits"))
}

fn light(name: &str, filter: Option<&str>, exposure: Option<f64>, night: &str) -> SessionFrame {
    SessionFrame::new(
        url(name),
        FrameInfo {
            width: 100,
            height: 80,
            channel_count: 1,
            metadata: ImageMetadata {
                exposure_time: exposure,
                filter: filter.map(str::to_string),
                date_obs: Some(night.to_string()),
                ..ImageMetadata::default()
            },
        },
    )
}

fn default_light(name: &str) -> SessionFrame {
    light(name, Some("DB"), Some(300.0), "2026-04-20T22:00:00")
}

#[derive(Clone, Copy)]
struct Spec {
    stars: usize,
    fwhm: Option<f64>,
    roundness: Option<f64>,
    signal: Option<f64>,
    background: f64,
}

fn metrics_spec() -> Spec {
    Spec {
        stars: 1000,
        fwhm: Some(3.0),
        roundness: Some(1.1),
        signal: Some(100.0),
        background: 0.125,
    }
}

impl Spec {
    fn stars(mut self, stars: usize) -> Spec {
        self.stars = stars;
        self
    }
    fn fwhm(mut self, fwhm: Option<f64>) -> Spec {
        self.fwhm = fwhm;
        self
    }
    fn roundness(mut self, roundness: Option<f64>) -> Spec {
        self.roundness = roundness;
        self
    }
    fn signal(mut self, signal: Option<f64>) -> Spec {
        self.signal = signal;
        self
    }
    fn background(mut self, background: f64) -> Spec {
        self.background = background;
        self
    }
    fn build(self) -> FrameMetrics {
        FrameMetrics {
            stars: self.stars,
            fwhm: self.fwhm,
            background: self.background,
            roundness: self.roundness,
            signal: self.signal,
        }
    }
}

const NAMES: [&str; 5] = ["l0", "l1", "l2", "l3", "l4"];

fn five_lights() -> Vec<SessionFrame> {
    NAMES.iter().map(|name| default_light(name)).collect()
}

/// Four good frames l0...l3 plus `fifth` as l4.
fn assess_four(fifth: Spec, good: Spec) -> BTreeMap<PathBuf, FrameAssessment> {
    let mut all = BTreeMap::new();
    for name in &NAMES[..4] {
        all.insert(url(name), good.build());
    }
    all.insert(url("l4"), fifth.build());
    FrameAssessment::assess(&five_lights(), &all)
}

fn urls(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| url(name)).collect()
}

fn none() -> BTreeSet<PathBuf> {
    BTreeSet::new()
}

#[test]
fn a_weak_frame_with_small_fwhm_is_marked_and_is_not_the_reference() {
    // Four good frames and a hazy one: few faint stars, small FWHM (noise blobs).
    let a = assess_four(
        metrics_spec().stars(600).fwhm(Some(2.0)).signal(Some(4.0)),
        metrics_spec().signal(Some(100.0)),
    );
    assert_eq!(
        a[&url("l4")].reasons,
        vec![AnalysisReason::WeakSignal { fraction: 0.04 }]
    );
    assert_eq!(
        a[&url("l4")].reasons[0].text(),
        "Signal 96 % below the median"
    );
    // The good frames score alike, so the first of them in the candidates' order wins; the marked one comes after them.
    assert_eq!(
        FrameAssessment::reference(&urls(&["l4", "l0", "l1", "l2", "l3"]), &a, &none()),
        Some(url("l0"))
    );
}

#[test]
fn each_threshold_marks_just_beyond_it_and_not_at_it() {
    // Medians are 1000 stars, FWHM 4, roundness 1.0, signal 128, background 0.125 (four of five frames are good).
    let good = metrics_spec()
        .stars(1000)
        .fwhm(Some(4.0))
        .roundness(Some(1.0))
        .signal(Some(128.0))
        .background(0.125);
    let reasons = |fifth: Spec| assess_four(fifth, good)[&url("l4")].reasons.clone();
    let base = || {
        metrics_spec()
            .stars(1000)
            .fwhm(Some(4.0))
            .signal(Some(128.0))
    };

    assert!(
        reasons(
            metrics_spec()
                .stars(500)
                .fwhm(Some(4.0))
                .signal(Some(128.0))
        )
        .is_empty()
    );
    assert_eq!(
        reasons(
            metrics_spec()
                .stars(499)
                .fwhm(Some(4.0))
                .signal(Some(128.0))
        ),
        vec![AnalysisReason::FewStars { fraction: 0.499 }]
    );
    assert!(reasons(base().fwhm(Some(6.0))).is_empty());
    assert_eq!(
        reasons(base().fwhm(Some(6.04))),
        vec![AnalysisReason::WideStars { ratio: 1.51 }]
    );
    assert!(reasons(base().roundness(Some(1.3))).is_empty());
    assert_eq!(
        reasons(base().roundness(Some(1.31))),
        vec![AnalysisReason::Elongated { roundness: 1.31 }]
    );
    assert!(reasons(base().signal(Some(64.0))).is_empty());
    assert_eq!(
        reasons(base().signal(Some(62.72))),
        vec![AnalysisReason::WeakSignal { fraction: 0.49 }]
    );
    assert!(reasons(base().background(0.1875)).is_empty());
    assert_eq!(
        reasons(base().background(0.1885)),
        vec![AnalysisReason::BrightSky {
            ratio: 0.1885 / 0.125
        }]
    );
}

#[test]
fn a_reason_never_states_the_limit_itself_as_being_beyond_it() {
    assert_eq!(
        AnalysisReason::WideStars { ratio: 1.504 }.text(),
        "FWHM 51 % above the median"
    );
    assert_eq!(
        AnalysisReason::BrightSky { ratio: 1.501 }.text(),
        "Background 51 % above the median"
    );
    assert_eq!(
        AnalysisReason::FewStars { fraction: 0.496 }.text(),
        "only 49 % of the stars"
    );
    assert_eq!(
        AnalysisReason::WeakSignal { fraction: 0.496 }.text(),
        "Signal 51 % below the median"
    );
    assert_eq!(
        AnalysisReason::Elongated { roundness: 1.304 }.text(),
        "Stars elongated (1.31)"
    );
    // Far beyond the limit the number is the plain rounded one.
    assert_eq!(
        AnalysisReason::WideStars { ratio: 2.1 }.text(),
        "FWHM 110 % above the median"
    );
    assert_eq!(
        AnalysisReason::FewStars { fraction: 0.11 }.text(),
        "only 11 % of the stars"
    );
    assert_eq!(
        AnalysisReason::Elongated { roundness: 2.142 }.text(),
        "Stars elongated (2.14)"
    );
}

#[test]
fn the_reasons_are_sorted_worst_first() {
    // FWHM 1.6 x (severity 1.07) and signal 0.1 x (severity 5).
    let a = assess_four(
        metrics_spec().fwhm(Some(4.8)).signal(Some(10.0)),
        metrics_spec(),
    );
    let reasons = &a[&url("l4")].reasons;
    assert_eq!(reasons.len(), 2);
    assert_eq!(
        reasons
            .iter()
            .map(AnalysisReason::metric)
            .collect::<Vec<_>>(),
        vec![AnalysisMetric::Signal, AnalysisMetric::Fwhm]
    );
    assert!(reasons[0].severity() > reasons[1].severity());
    assert_eq!(
        AnalysisReason::FewStars { fraction: 0.0 }.severity(),
        f64::INFINITY
    );
}

#[test]
fn reason_texts_in_english() {
    // The German texts and the decimal comma of the Swift test are SIDEREA-252.
    assert_eq!(
        AnalysisReason::Elongated { roundness: 1.456 }.text(),
        "Stars elongated (1.46)"
    );
    assert_eq!(
        AnalysisReason::FewStars { fraction: 0.11 }.text(),
        "only 11 % of the stars"
    );
    assert_eq!(
        AnalysisReason::WideStars { ratio: 1.6 }.text(),
        "FWHM 60 % above the median"
    );
    assert_eq!(
        AnalysisReason::BrightSky { ratio: 1.75 }.text(),
        "Background 75 % above the median"
    );
}

#[test]
fn groups_are_filter_times_exposure_across_sessions() {
    let lights = [
        light("a", Some("DB"), Some(300.0), "2026-04-20T22:00:00"),
        light("b", Some("db "), Some(300.0), "2026-04-27T22:00:00"),
        light("c", Some("DB"), Some(60.0), "2026-04-20T22:00:00"),
        light("d", Some("Ha"), Some(300.0), "2026-04-20T22:00:00"),
        light("e", None, Some(300.0), "2026-04-20T22:00:00"),
    ];
    let keys: Vec<_> = lights.iter().map(FrameAssessment::key_of).collect();
    assert_eq!(keys[0], keys[1]);
    let distinct: std::collections::HashSet<_> = keys.iter().collect();
    assert_eq!(distinct.len(), 4);
    assert_eq!(keys[0].title(), "DB · 300 s");
    assert_eq!(
        keys[4].title(),
        format!("{} · 300 s", StackingSession::NO_FILTER_NAME)
    );
}

#[test]
fn excluded_and_kept_frames_still_count_in_the_median() {
    // assess takes all lights and exclusion or "keep" is no input, so every frame of the group is in the median.
    let mut all = BTreeMap::new();
    for (name, stars) in NAMES.iter().zip([1000, 1000, 1000, 400, 400]) {
        all.insert(url(name), metrics_spec().stars(stars).build());
    }
    let a = FrameAssessment::assess(&five_lights(), &all);
    assert_eq!(
        a[&url("l3")].reasons,
        vec![AnalysisReason::FewStars { fraction: 0.4 }]
    );
    assert_eq!(
        a[&url("l4")].reasons,
        vec![AnalysisReason::FewStars { fraction: 0.4 }]
    );
    assert!(a[&url("l0")].reasons.is_empty());
    // With 400, 400, 400, 1000, 1000 the median is 400 and nobody is marked: the weak frames set the median.
    for (name, stars) in NAMES.iter().zip([400, 400, 400, 1000, 1000]) {
        all.insert(url(name), metrics_spec().stars(stars).build());
    }
    let b = FrameAssessment::assess(&five_lights(), &all);
    assert!(NAMES.iter().all(|name| b[&url(name)].reasons.is_empty()));
}

#[test]
fn fewer_than_three_frames_are_scored_but_not_marked() {
    let lights = [default_light("l0"), default_light("l1")];
    let all = BTreeMap::from([
        (url("l0"), metrics_spec().build()),
        (
            url("l1"),
            metrics_spec().stars(10).signal(Some(1.0)).build(),
        ),
    ]);
    let a = FrameAssessment::assess(&lights, &all);
    assert!(a[&url("l1")].reasons.is_empty());
    assert!(a[&url("l0")].score > 0.0);
    assert!(a[&url("l1")].score > 0.0);
    assert!(a[&url("l0")].score > a[&url("l1")].score);
    assert_eq!(
        FrameAssessment::reference(&urls(&["l1", "l0"]), &a, &none()),
        Some(url("l0"))
    );
}

#[test]
fn a_frame_without_stars_is_marked_and_scores_zero() {
    let cloud = metrics_spec()
        .stars(0)
        .fwhm(None)
        .roundness(None)
        .signal(None)
        .background(0.2);
    let a = assess_four(cloud, metrics_spec());
    assert_eq!(
        a[&url("l4")].reasons.first(),
        Some(&AnalysisReason::FewStars { fraction: 0.0 })
    );
    assert_eq!(a[&url("l4")].score, 0.0);
    assert!(a[&url("l0")].reasons.is_empty());
    assert!(a[&url("l0")].score > 0.0);
    let reversed: Vec<PathBuf> = NAMES.iter().rev().map(|name| url(name)).collect();
    assert_ne!(
        FrameAssessment::reference(&reversed, &a, &none()),
        Some(url("l4"))
    );
}

#[test]
fn a_zero_median_marks_nothing() {
    let black = metrics_spec()
        .stars(1000)
        .fwhm(Some(3.0))
        .roundness(Some(1.1))
        .signal(Some(0.0))
        .background(0.0);
    let a = assess_four(black.background(0.5), black);
    for name in NAMES {
        assert!(a[&url(name)].reasons.is_empty(), "{name}");
        assert!(a[&url(name)].score.is_finite(), "{name}");
    }
}

#[test]
fn a_missing_roundness_does_not_mark_and_counts_as_the_groups_median() {
    // The four good frames have roundness 1.2: l4 without one is not marked and scores like a frame with the median.
    let good = metrics_spec().roundness(Some(1.2));
    let a = assess_four(metrics_spec().roundness(None), good);
    assert!(a[&url("l4")].reasons.is_empty());
    assert_eq!(a[&url("l4")].score, a[&url("l0")].score);
    // A group without any roundness counts it as 1.
    let none = assess_four(
        metrics_spec().roundness(None),
        metrics_spec().roundness(None),
    );
    assert_eq!(none[&url("l4")].score, 1.0);
}

#[test]
fn a_group_that_is_oval_as_a_whole_marks_nobody() {
    let oval = metrics_spec().roundness(Some(1.35));
    let a = assess_four(oval, oval);
    assert!(NAMES.iter().all(|name| a[&url(name)].reasons.is_empty()));
}

#[test]
fn one_elongated_frame_among_round_ones_is_marked() {
    let a = assess_four(
        metrics_spec().roundness(Some(1.6)),
        metrics_spec().roundness(Some(1.1)),
    );
    assert_eq!(
        a[&url("l4")].reasons,
        vec![AnalysisReason::Elongated { roundness: 1.6 }]
    );
    assert!(a[&url("l0")].reasons.is_empty());
}

#[test]
fn roundness_marks_only_beyond_the_absolute_limit_and_the_group_factor() {
    // Median 1.25: 1.5 is exactly 1.2 x the median (not marked), 1.55 is beyond it.
    let oval = metrics_spec().roundness(Some(1.25));
    assert!(
        assess_four(metrics_spec().roundness(Some(1.5)), oval)[&url("l4")]
            .reasons
            .is_empty()
    );
    assert_eq!(
        assess_four(metrics_spec().roundness(Some(1.55)), oval)[&url("l4")].reasons,
        vec![AnalysisReason::Elongated { roundness: 1.55 }]
    );
    // Median 1.0: the factor gives 1.2, so the absolute limit 1.3 decides.
    let round = metrics_spec().roundness(Some(1.0));
    assert!(
        assess_four(metrics_spec().roundness(Some(1.3)), round)[&url("l4")]
            .reasons
            .is_empty()
    );
    assert_eq!(
        assess_four(metrics_spec().roundness(Some(1.31)), round)[&url("l4")].reasons,
        vec![AnalysisReason::Elongated { roundness: 1.31 }]
    );
    // Fewer than three frames with a roundness have no median: the absolute limit alone applies.
    let mut all = BTreeMap::new();
    for name in NAMES {
        all.insert(url(name), metrics_spec().roundness(None).build());
    }
    all.insert(url("l3"), metrics_spec().roundness(Some(1.35)).build());
    all.insert(url("l4"), metrics_spec().roundness(Some(1.35)).build());
    let b = FrameAssessment::assess(&five_lights(), &all);
    assert_eq!(
        b[&url("l3")].reasons,
        vec![AnalysisReason::Elongated { roundness: 1.35 }]
    );
}

#[test]
fn the_score_follows_the_formula() {
    // Medians: 1000 stars, FWHM 3, roundness 1.1, signal 100, background 0.125. l4: 3x the stars (capped at 2), 4x the signal
    // (capped at 2), FWHM ratio 0.7 (raised to 0.75), roundness 1.25, background 1.5 x the median.
    let a = assess_four(
        metrics_spec()
            .stars(3000)
            .fwhm(Some(2.1))
            .roundness(Some(1.25))
            .signal(Some(400.0))
            .background(0.1875),
        metrics_spec().signal(Some(100.0)),
    );
    let expected = 4.0 / (0.75 * 0.75 * 1.25 * 1.5);
    assert!((a[&url("l4")].score - expected).abs() < 1e-9);
    assert!(a[&url("l4")].reasons.is_empty());
    // A good frame at the median scores 1 / roundness.
    assert!((a[&url("l0")].score - 1.0 / 1.1).abs() < 1e-9);
    assert_eq!(a[&url("l4")].signal_ratio, Some(4.0));
}

#[test]
fn an_unmarked_hazy_frame_with_a_small_fwhm_does_not_become_the_reference() {
    // Fewer stars (900) and 60 % of the signal are not marked, the FWHM 2.1 comes from noise blobs: without the floor on the FWHM
    // ratio the squared FWHM term would put it above the good frames.
    let good = metrics_spec()
        .stars(1000)
        .fwhm(Some(3.0))
        .roundness(None)
        .signal(Some(100.0));
    let a = assess_four(
        metrics_spec()
            .stars(900)
            .fwhm(Some(2.1))
            .roundness(None)
            .signal(Some(60.0)),
        good,
    );
    assert!(a[&url("l4")].reasons.is_empty());
    assert!(a[&url("l4")].score < a[&url("l0")].score);
    assert_eq!(
        FrameAssessment::reference(&urls(&["l4", "l0", "l1", "l2", "l3"]), &a, &none()),
        Some(url("l0"))
    );
}

#[test]
fn values_that_are_not_finite_are_ignored() {
    let broken = FrameMetrics {
        stars: 1000,
        fwhm: Some(f64::NAN),
        background: f64::INFINITY,
        roundness: Some(f64::NAN),
        signal: Some(f64::INFINITY),
    };
    let mut all = BTreeMap::new();
    for name in &NAMES[..4] {
        all.insert(url(name), metrics_spec().build());
    }
    all.insert(url("l4"), broken);
    let a = FrameAssessment::assess(&five_lights(), &all);
    for name in NAMES {
        assert!(a[&url(name)].score.is_finite(), "{name}");
    }
    assert_eq!(
        AnalysisReason::WideStars { ratio: f64::NAN }.text(),
        "FWHM 0 % above the median"
    );
    assert_eq!(
        AnalysisReason::BrightSky {
            ratio: f64::INFINITY
        }
        .text(),
        "Background 0 % above the median"
    );
}

#[test]
fn kept_frames_count_as_unmarked_for_the_reference() {
    // l4 has fewer than half the stars but sharper, rounder stars: the best score, still marked.
    let good = metrics_spec()
        .stars(1000)
        .fwhm(Some(3.0))
        .roundness(Some(1.2));
    let a = assess_four(
        metrics_spec()
            .stars(480)
            .fwhm(Some(2.0))
            .roundness(Some(1.0)),
        good,
    );
    assert_eq!(
        a[&url("l4")].reasons,
        vec![AnalysisReason::FewStars { fraction: 0.48 }]
    );
    assert!(a[&url("l4")].score > a[&url("l0")].score);
    let candidates = urls(&NAMES);
    assert_eq!(
        FrameAssessment::reference(&candidates, &a, &none()),
        Some(url("l0"))
    );
    assert_eq!(
        FrameAssessment::reference(&candidates, &a, &BTreeSet::from([url("l4")])),
        Some(url("l4"))
    );
}

#[test]
fn the_reference_falls_back_to_the_best_marked_frame_and_is_none_without_assessments() {
    let mut all = BTreeMap::new();
    for (name, stars) in NAMES.iter().zip([1000, 1000, 1000, 400, 300]) {
        all.insert(url(name), metrics_spec().stars(stars).build());
    }
    let a = FrameAssessment::assess(&five_lights(), &all);
    assert!(!a[&url("l3")].reasons.is_empty() && !a[&url("l4")].reasons.is_empty());
    // Both candidates are marked: the better score wins, a candidate without assessment is passed over.
    assert_eq!(
        FrameAssessment::reference(&urls(&["l4", "zzz", "l3"]), &a, &none()),
        Some(url("l3"))
    );
    assert_eq!(
        FrameAssessment::reference(&urls(&["zzz"]), &a, &none()),
        None
    );
    assert_eq!(FrameAssessment::reference(&[], &a, &none()), None);
}

#[test]
fn unmeasured_frames_have_no_assessment() {
    let mut all = BTreeMap::new();
    for name in ["l0", "l1", "l3", "l4"] {
        all.insert(url(name), metrics_spec().build());
    }
    all.insert(url("l4"), metrics_spec().stars(100).build());
    let a = FrameAssessment::assess(&five_lights(), &all);
    assert!(!a.contains_key(&url("l2")));
    assert_eq!(a.len(), 4);
    // The median of the four measured frames is 1000 stars: l4 with 100 is marked.
    assert_eq!(
        a[&url("l4")].reasons,
        vec![AnalysisReason::FewStars { fraction: 0.1 }]
    );
}
