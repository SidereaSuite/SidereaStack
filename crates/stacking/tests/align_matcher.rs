//! Ports of the matcher and reference-choice tests of `AlignmentTests.swift` (SIDEREA-247).

mod align_support;

use std::collections::BTreeSet;

use align_support::{Random, star};
use stack_core::{SimilarityTransform, Star};
use stack_stacking::alignment::{AlignmentStep, StarMatcher};

const FIELD_WIDTH: f64 = 1200.0;
const FIELD_HEIGHT: f64 = 900.0;

fn random_field(count: usize, seed: u64) -> Vec<Star> {
    let mut random = Random::new(seed);
    (0..count)
        .map(|_| {
            let flux = (1.0 + 99.0 * random.next() * random.next()) as f32;
            let x = random.next() * FIELD_WIDTH;
            let y = random.next() * FIELD_HEIGHT;
            star(x, y, flux, flux / 10.0, 4.0)
        })
        .collect()
}

/// The frame as the camera saw it: `truth` applied to the reference, 15 % of the stars lost, 10 spurious ones added, every
/// position off by up to +-0.05 px.
fn observed_frame(reference: &[Star], truth: &SimilarityTransform) -> Vec<Star> {
    let mut random = Random::new(99);
    let mut frame = Vec::new();
    for star_of_reference in reference {
        if random.next() < 0.15 {
            continue;
        }
        let (moved_x, moved_y) = truth.apply(star_of_reference.x, star_of_reference.y);
        let x = moved_x + 0.1 * (random.next() - 0.5);
        let y = moved_y + 0.1 * (random.next() - 0.5);
        let flux = star_of_reference.flux * (0.8 + 0.4 * random.next()) as f32;
        frame.push(star(
            x,
            y,
            flux,
            star_of_reference.peak,
            star_of_reference.fwhm,
        ));
    }
    for _ in 0..10 {
        let flux = (1.0 + 99.0 * random.next() * random.next()) as f32;
        let x = random.next() * FIELD_WIDTH;
        let y = random.next() * FIELD_HEIGHT;
        frame.push(star(x, y, flux, flux / 10.0, 4.0));
    }
    frame
}

fn worst_deviation(found: &SimilarityTransform, truth: &SimilarityTransform) -> f64 {
    let mut worst = 0.0_f64;
    for x in (0..=1200).step_by(100) {
        for y in (0..=900).step_by(100) {
            let a = found.apply(f64::from(x), f64::from(y));
            let b = truth.apply(f64::from(x), f64::from(y));
            worst = worst.max((a.0 - b.0).hypot(a.1 - b.1));
        }
    }
    worst
}

#[test]
fn matcher_recovers_rotation_shift_and_scale_despite_missing_and_spurious_stars() {
    let reference = random_field(60, 7);
    let matcher = StarMatcher::default();
    let cases = [
        SimilarityTransform {
            scale: 1.002,
            rotation: 30.0 * std::f64::consts::PI / 180.0,
            tx: 37.3,
            ty: -12.8,
        },
        // meridian flip
        SimilarityTransform {
            scale: 1.0,
            rotation: std::f64::consts::PI,
            tx: 1150.0,
            ty: 880.0,
        },
    ];
    for truth in cases {
        let (found, matches) = matcher
            .transform(&reference, &observed_frame(&reference, &truth))
            .expect("a transform");
        assert!(worst_deviation(&found, &truth) < 0.05);
        assert!(matches >= 25, "only {matches} matches");
    }
}

/// Frames of another filter show the same stars in another order of brightness: the brightest few of both lists hardly overlap,
/// the brightest few hundred do.
#[test]
fn matcher_finds_the_transform_when_another_filter_reorders_the_brightness() {
    let reference = random_field(300, 11);
    let truth = SimilarityTransform {
        scale: 0.9985,
        rotation: -87.1 * std::f64::consts::PI / 180.0,
        tx: 1020.0,
        ty: 40.0,
    };
    let mut random = Random::new(5);
    let frame: Vec<Star> = reference
        .iter()
        .map(|star_of_reference| {
            let (x, y) = truth.apply(star_of_reference.x, star_of_reference.y);
            // another order of brightness
            let flux = (1.0 + 99.0 * random.next() * random.next()) as f32;
            star(x, y, flux, flux / 10.0, star_of_reference.fwhm)
        })
        .collect();
    // The premise: the 40 brightest stars of the two lists share few stars.
    let brightest = |stars: &[Star]| -> BTreeSet<usize> {
        let mut indices: Vec<usize> = (0..stars.len()).collect();
        indices.sort_by(|&a, &b| stars[b].flux.total_cmp(&stars[a].flux));
        indices.into_iter().take(40).collect()
    };
    let shared = brightest(&reference)
        .intersection(&brightest(&frame))
        .count();
    assert!(shared < StarMatcher::default().minimum_matches);

    let (found, matches) = StarMatcher::default()
        .transform(&reference, &frame)
        .expect("a transform");
    assert!(worst_deviation(&found, &truth) < 0.05);
    // The final fit takes every star of both lists, not only the 200 the search used.
    assert!(matches >= 280, "only {matches} matches");
}

#[test]
fn matcher_gives_up_on_unrelated_star_fields() {
    let result = StarMatcher::default().transform(&random_field(40, 1), &random_field(40, 2));
    assert!(result.is_none());
}

#[test]
fn matcher_returns_none_for_empty_input_and_for_fewer_than_three_stars() {
    let field = random_field(40, 3);
    let matcher = StarMatcher::default();
    assert!(matcher.transform(&[], &[]).is_none());
    assert!(matcher.transform(&[], &field).is_none());
    assert!(matcher.transform(&field, &[]).is_none());
    assert!(matcher.transform(&field[..2], &field).is_none());
    assert!(matcher.transform(&field, &field[..2]).is_none());
}

#[test]
fn matcher_rejects_a_mirrored_star_field() {
    // A reflection is no similarity transform: the mirror image of a field must not be matched to it.
    let reference = random_field(60, 7);
    let mirrored: Vec<Star> = reference
        .iter()
        .map(|star_of_reference| Star {
            x: FIELD_WIDTH - star_of_reference.x,
            ..*star_of_reference
        })
        .collect();
    assert!(
        StarMatcher::default()
            .transform(&reference, &mirrored)
            .is_none()
    );
    // The triangles are what finds the pairs: the field matched with itself backs its true pairs by dozens of triangles, the
    // mirror image only by chance matches (opposite orientation).
    let matcher = StarMatcher::default();
    let field = &reference[..40];
    let same_votes = matcher
        .voted_pairs(field, field)
        .first()
        .map_or(0, |pair| pair.votes);
    let mirror_votes = matcher
        .voted_pairs(field, &mirrored[..40])
        .first()
        .map_or(0, |pair| pair.votes);
    assert!(same_votes >= 20, "same field: {same_votes} votes");
    assert!(
        mirror_votes * 3 < same_votes,
        "mirror image: {mirror_votes} votes"
    );
}

// MARK: Reference choice

fn stars(count: usize, fwhm: f32) -> Vec<Star> {
    (0..count)
        .map(|index| star(index as f64 * 10.0, index as f64 * 7.0, 10.0, 1.0, fwhm))
        .collect()
}

#[test]
fn best_reference_prefers_the_sharper_frame() {
    let lists = [
        Some(stars(10, 4.5)),
        Some(stars(10, 3.0)),
        Some(stars(10, 3.8)),
    ];
    assert_eq!(AlignmentStep::best_reference(&lists, 6), Some(1));
}

#[test]
fn best_reference_ignores_a_sharp_frame_with_less_than_half_the_stars_of_the_richest() {
    // 4 stars is less than half of 10: too sparse, however sharp. 5 would be exactly half and still count.
    assert_eq!(
        AlignmentStep::best_reference(&[Some(stars(10, 5.0)), Some(stars(4, 2.0))], 3),
        Some(0)
    );
    assert_eq!(
        AlignmentStep::best_reference(&[Some(stars(10, 5.0)), Some(stars(5, 2.0))], 3),
        Some(1)
    );
}

#[test]
fn best_reference_skips_unreadable_frames() {
    assert_eq!(
        AlignmentStep::best_reference(&[None, Some(stars(8, 4.0)), None], 6),
        Some(1)
    );
    assert_eq!(
        AlignmentStep::best_reference(&[None::<Vec<Star>>, None], 6),
        None
    );
}

#[test]
fn best_reference_is_none_when_no_frame_has_enough_stars() {
    assert_eq!(
        AlignmentStep::best_reference(&[Some(stars(5, 3.0)), Some(stars(2, 3.0)), None], 6),
        None
    );
    assert_eq!(
        AlignmentStep::best_reference(&[] as &[Option<Vec<Star>>], 6),
        None
    );
}

#[test]
fn the_median_fwhm_is_the_middle_value_and_zero_without_stars() {
    assert_eq!(AlignmentStep::median_fwhm(&[]), 0.0);
    let mixed = [
        star(0.0, 0.0, 1.0, 1.0, 5.0),
        star(1.0, 1.0, 1.0, 1.0, 2.0),
        star(2.0, 2.0, 1.0, 1.0, 3.0),
    ];
    assert_eq!(AlignmentStep::median_fwhm(&mixed), 3.0);
}

#[test]
fn a_hypothesis_that_scales_the_field_by_more_than_two_is_not_a_match() {
    // Triangle ratios do not change with scale, so only the scale limit of the hypotheses keeps a frame of another field of view
    // (or a false match) from being taken as an alignment.
    let reference = random_field(60, 7);
    let truth = SimilarityTransform {
        scale: 3.0,
        rotation: 0.3,
        tx: 10.0,
        ty: -5.0,
    };
    assert!(
        StarMatcher::default()
            .transform(&reference, &observed_frame(&reference, &truth))
            .is_none()
    );
}
