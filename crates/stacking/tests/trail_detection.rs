//! Port of `TrailDetectionTests.swift` (finding trails): synthetic frames with a sky gradient, noise, Gaussian stars and straight
//! trails with a Gaussian cross-section (`trail_support`).

mod trail_support;

use stack_stacking::trail_detection::{TrailDetector, WorkingScale, masking_trails};
use trail_support::{Noise, Scene, Star, Streak, add_stars, angle_difference};

fn detect(image: &stack_core::ImageBuffer) -> Vec<stack_stacking::trail_detection::Trail> {
    TrailDetector::default().detect(image)
}

// MARK: Finding trails

#[test]
fn finds_one_trail_at_any_angle_with_angle_and_position_close() {
    for degrees in [0.0, 90.0, 20.0, 45.0, 84.0, 160.0, 89.7, 90.3, 179.5] {
        let center = (128.0, 96.0);
        let image = Scene::new(256, 192)
            .streaks(vec![Streak::through(center, degrees)])
            .build();
        let trails = detect(&image);

        assert_eq!(trails.len(), 1, "angle {degrees}: {} trails", trails.len());
        let trail = &trails[0];
        assert!(
            angle_difference(trail.direction(), degrees) < 0.3,
            "angle {degrees}: found {}",
            trail.direction()
        );
        let off = trail.distance(center.0, center.1);
        assert!(off < 0.7, "angle {degrees}: off by {off} px");
        // The trail runs through the whole frame, so nearly all of the line inside it is lit.
        assert!(trail.length() > 0.9 * image.width().min(image.height()) as f64);
    }
}

#[test]
fn measures_the_width_across_the_line() {
    // FWHM = 2.355 sigma. A wide line is within 10 %, a thin one reads wider because the profile is sampled bilinearly (15 %).
    for (sigma, tolerance, angles) in [(1.3, 0.15, [45.0, 90.0]), (3.0, 0.10, [0.0, 90.0])] {
        for degrees in angles {
            let image = Scene::new(256, 192)
                .streaks(vec![Streak::through((128.0, 96.0), degrees).sigma(sigma)])
                .build();
            let trails = detect(&image);
            let trail = trails.first().expect("a trail");
            let expected = 2.355 * sigma;
            assert!(
                (trail.width - expected).abs() < tolerance * expected,
                "sigma {sigma} at {degrees} deg: width {}, expected about {expected}",
                trail.width
            );
        }
    }
}

#[test]
fn finds_a_fairly_faint_trail_at_full_size() {
    // 0.02 is 5 sigma of the noise at the center of the line.
    let image = Scene::new(256, 192)
        .streaks(vec![Streak::through((128.0, 96.0), 25.0).amplitude(0.02)])
        .build();
    let trails = detect(&image);
    let trail = trails.first().expect("a trail");
    assert!(angle_difference(trail.direction(), 25.0) < 0.5);
    assert!(trail.distance(128.0, 96.0) < 0.8);
}

#[test]
fn a_trail_that_is_barely_above_the_noise_in_every_pixel_is_found_in_the_reduced_copy() {
    // 0.011 is below 3 sigma in every pixel; averaged over boxes of 2 x 2 the line stands out.
    let image = Scene::new(512, 384)
        .streaks(vec![Streak::through((256.0, 192.0), 25.0).amplitude(0.011)])
        .build();
    let detector = TrailDetector {
        max_working_dimension: 256,
        ..TrailDetector::default()
    };
    let trails = detector.detect(&image);
    let trail = trails.first().expect("a trail");
    assert!(angle_difference(trail.direction(), 25.0) < 0.5);
    assert!(trail.distance(256.0, 192.0) < 0.8);
}

#[test]
fn finds_both_of_two_crossing_trails() {
    let image = Scene::new(256, 192)
        .streaks(vec![
            Streak::through((128.0, 96.0), 25.0),
            Streak::through((136.0, 90.0), 118.0),
        ])
        .build();
    let trails = detect(&image);

    assert_eq!(trails.len(), 2);
    for (degrees, point) in [(25.0, (128.0, 96.0)), (118.0, (136.0, 90.0))] {
        let found = trails
            .iter()
            .find(|trail| angle_difference(trail.direction(), degrees) < 0.4)
            .unwrap_or_else(|| panic!("no trail at {degrees} deg"));
        assert!(found.distance(point.0, point.1) < 0.8);
    }
}

#[test]
fn a_trail_through_part_of_the_frame_is_only_masked_there() {
    // From (40, 150) to (180, 75): about 159 px long inside a 256 x 192 frame whose line runs on to both sides.
    let image = Scene::new(256, 192)
        .streaks(vec![Streak::between((40.0, 150.0), (180.0, 75.0))])
        .build();
    let trails = detect(&image);
    let trail = trails.first().expect("a trail");

    assert_eq!(trail.segments.len(), 1);
    let segment = trail.segments[0];
    let mut ends = [(segment.x0, segment.y0), (segment.x1, segment.y1)];
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        (ends[0].0 - 40.0).hypot(ends[0].1 - 150.0) < 8.0,
        "start {:?}",
        ends[0]
    );
    assert!(
        (ends[1].0 - 180.0).hypot(ends[1].1 - 75.0) < 8.0,
        "end {:?}",
        ends[1]
    );

    let masked = masking_trails(&image, &trails);
    let is_masked = |x: usize, y: usize| masked.pixels()[y * image.width() + x].is_nan();
    // Inside the stretch, on the line: blanked. Beyond its ends, along the same line: untouched.
    assert!(is_masked(110, 112));
    assert!(is_masked(68, 135));
    assert!(!is_masked(10, 166));
    assert!(!is_masked(220, 54));
    // Beside the line, farther than the strip is wide: untouched.
    assert!(!is_masked(110, 112 - 14));
    assert!(!is_masked(110, 112 + 14));
}

#[test]
fn a_trail_through_part_of_the_frame_keeps_its_ends_at_every_working_scale() {
    // The frame is looked at as 160 x 120 (factor 2: 320 x 240, factor 3: 480 x 360), the line refined in the full frame. The streak
    // stops at its ends, so where the light ends is known.
    for factor in [2_usize, 3] {
        let f = factor as f64;
        let (a, b) = ((25.0 * f, 95.0 * f), (115.0 * f, 50.0 * f));
        let image = Scene::new(160 * factor, 120 * factor)
            .streaks(vec![Streak::between(a, b).flat_ends()])
            .build();
        let detector = TrailDetector {
            max_working_dimension: 160,
            ..TrailDetector::default()
        };
        let trails = detector.detect(&image);

        assert_eq!(trails.len(), 1, "factor {factor}");
        let trail = &trails[0];
        assert_eq!(trail.segments.len(), 1, "factor {factor}");
        let segment = trail.segments[0];
        let length = (b.0 - a.0).hypot(b.1 - a.1);
        let (ux, uy) = ((b.0 - a.0) / length, (b.1 - a.1) / length);
        let mut ends = [(segment.x0, segment.y0), (segment.x1, segment.y1)];
        ends.sort_by(|p, q| p.0.total_cmp(&q.0));
        // How far each end lies beyond the end of the light along the line (negative: short of it) and beside the line. A lit box of
        // the working copy may hold only the tip of the streak, so the end is never short and over by up to a working pixel and a bit.
        let beyond_start = (a.0 - ends[0].0) * ux + (a.1 - ends[0].1) * uy;
        let beyond_end = (ends[1].0 - b.0) * ux + (ends[1].1 - b.1) * uy;
        assert!(
            beyond_start > -0.5 && beyond_start < f + 1.0,
            "factor {factor}: start beyond the light by {beyond_start} px"
        );
        assert!(
            beyond_end > -0.5 && beyond_end < f + 1.0,
            "factor {factor}: end beyond the light by {beyond_end} px"
        );
        assert!(((ends[0].0 - a.0) * -uy + (ends[0].1 - a.1) * ux).abs() < 0.6);
        assert!(((ends[1].0 - b.0) * -uy + (ends[1].1 - b.1) * ux).abs() < 0.6);
        assert!(trail.distance((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0) < 0.6);
    }
}

#[test]
fn a_line_of_the_working_copy_lands_on_the_centers_of_its_boxes_in_the_full_frame() {
    for factor in 1..=4_usize {
        // Working pixel (3, 5) is the mean of the full-frame pixels from factor*3 to factor*3 + factor - 1 and so sits at their middle.
        let center = WorkingScale::full_frame_point(3.0, 5.0, factor);
        assert_eq!(
            center,
            (
                3.0 * factor as f64 + (factor - 1) as f64 / 2.0,
                5.0 * factor as f64 + (factor - 1) as f64 / 2.0
            )
        );

        // Every point of a line of the working copy maps onto the mapped line, at any angle.
        for degrees in [0.0_f64, 20.0, 45.0, 100.0, 160.0] {
            let theta = (degrees + 90.0) * std::f64::consts::PI / 180.0;
            let (c, s) = (theta.cos(), theta.sin());
            let rho = 37.0 * c + 21.0 * s;
            let (mapped_theta, mapped_rho) = WorkingScale::full_frame_line(theta, rho, factor);
            assert_eq!(mapped_theta, theta);
            let mut along = -30.0;
            while along <= 30.0 {
                let point = WorkingScale::full_frame_point(
                    rho * c - along * s,
                    rho * s + along * c,
                    factor,
                );
                let distance = (point.0 * mapped_theta.cos() + point.1 * mapped_theta.sin()
                    - mapped_rho)
                    .abs();
                assert!(
                    distance < 1e-9,
                    "{degrees} deg, factor {factor}: {distance} px off"
                );
                along += 7.5;
            }
        }
    }
}

// MARK: Staying quiet

#[test]
fn finds_nothing_in_a_dense_star_field_with_noise() {
    let image = Scene::new(256, 192).stars(250).seed(11).build();
    assert!(detect(&image).is_empty());
}

#[test]
fn a_row_of_stars_is_no_trail() {
    // Bright stars on one straight line, 26 px apart: they line up, but nothing connects them.
    let mut noise = Noise::new(5);
    let mut image = Scene::new(256, 192).stars(15).seed(5).build();
    let row: Vec<Star> = (0..9)
        .map(|index| {
            let position = f64::from(index);
            Star {
                x: 16.0 + 26.0 * position,
                y: 40.0 + 9.0 * position,
                amplitude: (0.2 + 0.3 * noise.uniform()) as f32,
            }
        })
        .collect();
    add_stars(&mut image, &row, 0);
    assert!(detect(&image).is_empty());
}

#[test]
fn a_broad_smear_is_no_trail() {
    // A fat band (sigma 5, 12 px wide) whose lit stretch is only about 8 times as long as it is wide: a nebula or a comet tail.
    let image = Scene::new(256, 192)
        .streaks(vec![
            Streak::through((128.0, 96.0), 20.0)
                .amplitude(0.06)
                .sigma(5.0),
        ])
        .build();
    assert!(detect(&image).is_empty());
}

#[test]
fn a_saturated_star_with_a_halo_and_short_rays_is_no_trail() {
    // Clipped at 1, a broad halo around it, and a cross of rays that are each 18 px long, 36 px through the star: less than a tenth
    // of the diagonal each, so what lies outside the star's margin on a line through it is too little to be a trail.
    let mut image = Scene::new(256, 192)
        .stars(12)
        .extra_stars(vec![Star {
            x: 128.0,
            y: 96.0,
            amplitude: 1.5,
        }])
        .streaks(vec![
            Streak::between((110.0, 96.0), (146.0, 96.0))
                .amplitude(0.15)
                .sigma(1.2),
            Streak::between((128.0, 78.0), (128.0, 114.0))
                .amplitude(0.15)
                .sigma(1.2),
        ])
        .build();
    add_stars(
        &mut image,
        &[Star {
            x: 128.0,
            y: 96.0,
            amplitude: 0.3,
        }],
        0,
    );
    for value in image.pixels_mut() {
        if *value > 1.0 {
            *value = 1.0;
        }
    }
    assert!(detect(&image).is_empty());
}

#[test]
fn a_strong_gradient_without_any_nan_is_no_trail() {
    // The sky rises by 0.5 across and by 0.25 down (the weak default gradient is 0.02): far more than the noise (0.004) per tile, so
    // the background of a tile is a poor guess for the corners next to it.
    assert!(detect(&Scene::new(256, 192).stars(12).slope(25.0).build()).is_empty());
}

#[test]
fn a_trail_through_a_dense_star_field_is_found_where_stars_stand_on_the_line() {
    // Bright stars right on the line of the streak, 31 and 34 px apart: each blanks about 14.6 px of it (its margin), so 53 and 57 % of
    // the samples on the line are known, and all of the known ones are lit. Held against the whole line, the lit share would be under
    // the 60 % that are asked for.
    for spacing in [31.0_f64, 34.0] {
        let (dx, dy) = (
            (20.0 * std::f64::consts::PI / 180.0).cos(),
            (20.0 * std::f64::consts::PI / 180.0).sin(),
        );
        let mut on_the_line = Vec::new();
        for step in -4..=4 {
            let (x, y) = (
                128.0 + f64::from(step) * spacing * dx,
                96.0 + f64::from(step) * spacing * dy,
            );
            if x > 8.0 && x < 248.0 && y > 8.0 && y < 184.0 {
                on_the_line.push(Star {
                    x,
                    y,
                    amplitude: 0.3,
                });
            }
        }
        let image = Scene::new(256, 192)
            .stars(10)
            .extra_stars(on_the_line)
            .streaks(vec![Streak::through((128.0, 96.0), 20.0)])
            .build();
        let trails = detect(&image);
        let trail = trails.first().expect("a trail");
        assert!(
            angle_difference(trail.direction(), 20.0) < 0.3 && trail.distance(128.0, 96.0) < 0.7,
            "spacing {spacing}"
        );
        assert!(
            trail.length() > 250.0,
            "spacing {spacing}: found {} px of about 273",
            trail.length()
        );
    }
}

// MARK: Channels and NaN

#[test]
fn rgb_is_detected_on_the_mean_of_the_channels_and_masked_in_all() {
    // The mean of the channels is the amplitude of the mono scene.
    let color = Scene::new(256, 192)
        .channels(3)
        .streaks(vec![
            Streak::through((128.0, 96.0), 35.0).gains([1.6, 0.8, 0.6]),
        ])
        .build();
    let trails = detect(&color);
    assert_eq!(trails.len(), 1);
    let trail = &trails[0];
    assert!(angle_difference(trail.direction(), 35.0) < 0.3 && trail.distance(128.0, 96.0) < 0.7);

    let masked = masking_trails(&color, &trails);
    let plane = color.width() * color.height();
    let on_the_line = 96 * color.width() + 128;
    for channel in 0..3 {
        assert!(masked.pixels()[channel * plane + on_the_line].is_nan());
    }
    // The same positions in every channel, and no other.
    let same_everywhere = (0..plane).all(|index| {
        let blanked: Vec<bool> = (0..3)
            .map(|channel| masked.pixels()[channel * plane + index].is_nan())
            .collect();
        blanked[0] == blanked[1] && blanked[1] == blanked[2]
    });
    assert!(same_everywhere);
    assert!(
        masked.pixels()[..plane]
            .iter()
            .filter(|v| v.is_nan())
            .count()
            > 500
    );
}

#[test]
fn nan_borders_like_those_of_an_aligned_frame_do_not_disturb() {
    // No trail: the straight edge of an empty border is no trail either, also where the border is wider than a tile of the background
    // grid (32 px), so that a tile has no data and a strong gradient of the sky makes the guess at the background next to it a bad one.
    assert!(
        detect(
            &Scene::new(256, 192)
                .slope(8.0)
                .nan(vec![(0..256, 152..192)])
                .build()
        )
        .is_empty()
    );

    // Empty borders on all four sides, as a frame aligned with a shift and a turn has them, and a trail through the data.
    let borders = || {
        vec![
            (0..18, 0..192),
            (0..256, 0..12),
            (216..256, 0..192),
            (0..256, 156..192),
        ]
    };
    assert!(detect(&Scene::new(256, 192).slope(8.0).nan(borders()).build()).is_empty());

    let image = Scene::new(256, 192)
        .slope(8.0)
        .streaks(vec![Streak::through((128.0, 96.0), 40.0)])
        .nan(borders())
        .build();
    let trails = detect(&image);
    assert_eq!(trails.len(), 1);
    let trail = &trails[0];
    assert!(angle_difference(trail.direction(), 40.0) < 0.3 && trail.distance(128.0, 96.0) < 0.7);
    assert!(trail.length() > 100.0);
    // Where the data ends, the trail ends.
    for segment in &trail.segments {
        for (x, y) in [(segment.x0, segment.y0), (segment.x1, segment.y1)] {
            assert!(
                (16.0..=218.0).contains(&x) && (10.0..=158.0).contains(&y),
                "({x}, {y})"
            );
        }
    }
    let masked = masking_trails(&image, &trails);
    let nan_count = |pixels: &[f32]| pixels.iter().filter(|v| v.is_nan()).count();
    assert!(nan_count(masked.pixels()) > nan_count(image.pixels()));
}

// MARK: Working at a smaller scale

#[test]
fn a_reduced_working_copy_still_gives_the_line_to_sub_pixel_precision() {
    // 512 x 384 looked at as 256 x 192 (factor 2), the line refined in the full frame.
    let image = Scene::new(512, 384)
        .streaks(vec![
            Streak::through((256.0, 192.0), 33.0)
                .amplitude(0.03)
                .sigma(2.0),
        ])
        .build();
    let detector = TrailDetector {
        max_working_dimension: 256,
        ..TrailDetector::default()
    };
    let trails = detector.detect(&image);
    let trail = trails.first().expect("a trail");

    assert!(
        angle_difference(trail.direction(), 33.0) < 0.2,
        "found {}",
        trail.direction()
    );
    assert!(trail.distance(256.0, 192.0) < 0.7);
    assert!(
        (trail.width - 2.355 * 2.0).abs() < 1.5,
        "width {}",
        trail.width
    );
    // Segment ends are in the coordinates of the full frame.
    let longest = trail
        .segments
        .iter()
        .map(|segment| segment.length())
        .fold(0.0, f64::max);
    assert!(
        longest > 0.9 * 512.0 / (33.0_f64 * std::f64::consts::PI / 180.0).cos(),
        "longest segment {longest}"
    );
}

// MARK: Small and odd frames

#[test]
fn a_frame_with_a_side_under_32_pixels_has_no_trails() {
    for (width, height) in [(31, 200), (200, 31), (31, 31), (8, 8)] {
        let streak = Streak::through(
            (width as f64 / 2.0, height as f64 / 2.0),
            if width > height { 0.0 } else { 90.0 },
        );
        let image = Scene::new(width, height)
            .stars(3)
            .streaks(vec![streak])
            .build();
        assert!(detect(&image).is_empty(), "{width} x {height}");
    }
}

#[test]
fn a_frame_just_over_32_pixels_is_searched() {
    for (width, height, degrees) in [(33_usize, 200_usize, 90.0), (200, 33, 0.0)] {
        let center = (width as f64 / 2.0, height as f64 / 2.0);
        let image = Scene::new(width, height)
            .stars(3)
            .streaks(vec![Streak::through(center, degrees)])
            .build();
        let trails = detect(&image);
        assert_eq!(trails.len(), 1, "{width} x {height}");
        let trail = &trails[0];
        assert!(
            angle_difference(trail.direction(), degrees) < 0.5
                && trail.distance(center.0, center.1) < 0.7
        );
        // The last tile of such a frame is a single pixel wide and the corner tile has too few pixels to be measured, so the 3 x 3
        // tiles around it count as unknown: the trail is 160 of 200 px long here (it is whole from 36 px on).
        assert!(trail.length() > 150.0, "found {} px", trail.length());
    }
    assert!(detect(&Scene::new(33, 33).stars(3).build()).is_empty());
}

#[test]
fn a_very_flat_frame_is_searched_along_its_long_side() {
    // 2000 x 40: the working copy is 1000 x 20, a single row of tiles that is not even one tile high.
    let streak = Streak::between((-10.0, 20.0), (2010.0, 20.0));
    let image = Scene::new(2000, 40).stars(10).streaks(vec![streak]).build();
    let trails = detect(&image);
    let trail = trails.first().expect("a trail");
    assert!(angle_difference(trail.direction(), 0.0) < 0.3 && trail.distance(1000.0, 20.0) < 0.7);
    assert!(trail.length() > 1990.0);
    assert!(detect(&Scene::new(2000, 40).stars(10).build()).is_empty());
}
