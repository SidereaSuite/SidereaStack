//! Remove stars, edit, put the stars back (SIDEREA-266): the second image of a step opens as a window of its own, also when the step
//! is pasted, and a module with an image parameter finds the pixels of another window (Apply, live preview, an edit project).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use stack_app_lib::documents::{Documents, OpenedDto};
use stack_core::{ImageBuffer, ImageReference, ParameterValue, ParameterValues, StepMask};
use stack_io::{FitsWriter, ImageWriter};
use stack_session::PreviewStatus;
use uuid::Uuid;

const REMOVE_STARS: &str = "builtin.remove-stars";
const RECOMBINE: &str = "builtin.star-recombine";
const WIDTH: usize = 200;
const HEIGHT: usize = 150;

fn folder(name: &str) -> PathBuf {
    let path = std::env::temp_dir()
        .join(format!("siderea-companion-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();
    path
}

/// A sky of 0.1 with a gentle gradient, a little noise and four Gaussian stars, as the Remove Stars tests of the modules use.
fn starry_sky() -> ImageBuffer {
    let stars = [
        (40.3, 40.4, 0.5, 2.0),
        (120.6, 50.2, 0.4, 2.4),
        (70.2, 105.7, 0.3, 2.0),
        (160.5, 110.3, 0.45, 1.8),
    ];
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let mut noise = || -> f32 {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let a = ((state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64;
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let b = ((state >> 11) as f64 + 0.5) / (1_u64 << 53) as f64;
        ((-2.0 * a.ln()).sqrt() * (2.0 * std::f64::consts::PI * b).cos()) as f32
    };
    let mut pixels = vec![0.0_f32; WIDTH * HEIGHT];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            pixels[y * WIDTH + x] = 0.1 + 0.05 * x as f32 / WIDTH as f32 + 0.004 * noise();
        }
    }
    for (sx, sy, amplitude, sigma) in stars {
        let reach = (6.0_f64 * sigma).ceil() as i64;
        for y in 0.max(sy as i64 - reach)..=(HEIGHT as i64 - 1).min(sy as i64 + reach) {
            for x in 0.max(sx as i64 - reach)..=(WIDTH as i64 - 1).min(sx as i64 + reach) {
                let (dx, dy) = (x as f64 - sx, y as f64 - sy);
                pixels[y as usize * WIDTH + x as usize] +=
                    amplitude * (-(dx * dx + dy * dy) / (2.0 * sigma * sigma)).exp() as f32;
            }
        }
    }
    ImageBuffer::new(WIDTH, HEIGHT, 1, pixels).unwrap()
}

fn sky_file(folder: &Path, name: &str) -> PathBuf {
    let path = folder.join(name);
    FitsWriter.write(&starry_sky(), &path).unwrap();
    path
}

fn id(opened: &OpenedDto) -> Uuid {
    Uuid::parse_str(&opened.id).unwrap()
}

fn pixels_of(documents: &Documents, window: Uuid) -> Vec<f32> {
    documents
        .workspace(window)
        .unwrap()
        .session()
        .current_image()
        .unwrap()
        .pixels()
        .to_vec()
}

fn remove_stars() -> ParameterValues {
    let mut values = ParameterValues::new();
    values.set("strength", ParameterValue::Number(1.0));
    values.set("maskGrowth", ParameterValue::Number(3.0));
    values.set("includeLarge", ParameterValue::Toggle(false));
    values
}

/// Recombine Stars with the image of the window titled `title`, mode Add (the inverse of Remove Stars on the linear pair).
fn recombine(title: &str) -> ParameterValues {
    let mut values = ParameterValues::new();
    values.set(
        "image",
        ParameterValue::Image(Some(ImageReference {
            title: title.to_string(),
            path: None,
        })),
    );
    values.set("blend", ParameterValue::Choice("add".to_string()));
    values.set("strength", ParameterValue::Number(1.0));
    values
}

fn chosen(window: Uuid) -> BTreeMap<String, String> {
    BTreeMap::from([("image".to_string(), window.hyphenated().to_string())])
}

/// Removes the stars of the window `original` and returns the window the stars opened in.
fn split(documents: &Documents, original: Uuid) -> OpenedDto {
    documents
        .apply(
            original,
            REMOVE_STARS,
            remove_stars(),
            StepMask::none(),
            &BTreeMap::new(),
        )
        .unwrap()
        .expect("Remove Stars opens the stars as a window")
}

/// The stars were put back: where Remove Stars took something away the sum is the original again (to float rounding). Where its
/// fill came out brighter than the original (a noise pixel in a star's mask) the stars image holds 0 and the sum keeps the fill,
/// so there the result may differ, but only by noise.
fn assert_stars_are_back(restored: &[f32], starless: &[f32], original: &[f32]) {
    assert_eq!(restored.len(), original.len());
    let mut worst_elsewhere = 0.0_f32;
    for ((back, rest), first) in restored.iter().zip(starless).zip(original) {
        if first >= rest {
            assert!((back - first).abs() <= 1e-5, "{back} is not {first}");
        } else {
            worst_elsewhere = worst_elsewhere.max((back - first).abs());
        }
    }
    assert!(
        worst_elsewhere < 0.02,
        "the fill differs by {worst_elsewhere}"
    );
    let peak = |pixels: &[f32]| pixels.iter().copied().fold(0.0_f32, f32::max);
    assert!(
        peak(restored) > peak(starless) + 0.3,
        "the stars are in the image again"
    );
}

#[test]
fn removing_the_stars_opens_them_as_a_window_of_their_own() {
    let root = folder("remove");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let before = pixels_of(&documents, original);

    let stars = split(&documents, original);

    assert_eq!(documents.len(), 2);
    assert_eq!(stars.document.name, "m45 – Stars");
    assert_eq!(
        (stars.document.width, stars.document.height),
        (WIDTH, HEIGHT)
    );
    // The work goes on in the image the step ran on.
    assert_eq!(documents.active_id(), Some(original));
    assert_eq!(stars.canvas["desktops"][0]["activeId"], id_text(original));
    let stars_window = documents.workspace(id(&stars)).unwrap();
    assert_eq!(
        stars_window.snapshot().history.len(),
        0,
        "an image of its own"
    );
    // The step is in the original's history; its pixels went to the stars.
    let starless = pixels_of(&documents, original);
    let star_pixels = pixels_of(&documents, id(&stars));
    assert!(star_pixels.iter().any(|value| *value > 0.3));
    let sum: Vec<f32> = starless
        .iter()
        .zip(&star_pixels)
        .map(|(rest, star)| rest + star)
        .collect();
    assert_stars_are_back(&sum, &starless, &before);
}

fn id_text(window: Uuid) -> String {
    stack_app_lib::documents::id_text(window)
}

#[test]
fn recombining_with_the_stars_window_puts_the_stars_back() {
    let root = folder("recombine");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let before = pixels_of(&documents, original);
    let stars = split(&documents, original);
    let starless = pixels_of(&documents, original);

    let reopened = documents
        .apply(
            original,
            RECOMBINE,
            recombine(&stars.document.name),
            StepMask::none(),
            &chosen(id(&stars)),
        )
        .unwrap();

    assert!(reopened.is_none(), "Recombine Stars makes no second image");
    assert_stars_are_back(&pixels_of(&documents, original), &starless, &before);
    // The history keeps the reference, never the pixels.
    let steps = documents
        .workspace(original)
        .unwrap()
        .session()
        .applied_steps();
    assert_eq!(steps.len(), 2);
    assert!(matches!(
        steps[1].parameters.get("image"),
        Some(ParameterValue::Image(Some(reference))) if reference.title == "m45 – Stars"
    ));
}

#[test]
fn an_image_parameter_without_a_window_id_is_found_by_its_name() {
    let root = folder("by-name");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let before = pixels_of(&documents, original);
    let stars = split(&documents, original);
    let starless = pixels_of(&documents, original);

    documents
        .apply(
            original,
            RECOMBINE,
            recombine(&stars.document.name),
            StepMask::none(),
            &BTreeMap::new(),
        )
        .unwrap();

    assert_stars_are_back(&pixels_of(&documents, original), &starless, &before);
}

#[test]
fn a_closed_stars_window_leaves_the_module_without_an_image() {
    let root = folder("closed");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let stars = split(&documents, original);
    documents.close(id(&stars));

    let Err(error) = documents.apply(
        original,
        RECOMBINE,
        recombine(&stars.document.name),
        StepMask::none(),
        &chosen(id(&stars)),
    ) else {
        panic!("the module needs the image that is gone");
    };

    assert!(error.0.contains("Choose the open image"), "{}", error.0);
    assert_eq!(
        documents
            .workspace(original)
            .unwrap()
            .snapshot()
            .history
            .len(),
        1,
        "nothing was added to the history"
    );
}

#[test]
fn two_windows_of_the_same_name_are_never_guessed_unless_the_menu_chose_one() {
    let root = folder("ambiguous");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let stars = split(&documents, original);
    // A second window with the same title.
    let _twin = documents
        .open_image(starry_sky(), &stars.document.name)
        .unwrap();

    let by_name = documents.apply(
        original,
        RECOMBINE,
        recombine(&stars.document.name),
        StepMask::none(),
        &BTreeMap::new(),
    );
    assert!(by_name.is_err(), "two images fit, none is guessed");

    // The window the menu chose is the one that counts.
    let first_choice = documents.apply(
        original,
        RECOMBINE,
        recombine(&stars.document.name),
        StepMask::none(),
        &chosen(id(&stars)),
    );
    assert!(first_choice.is_ok());
}

#[test]
fn pasting_a_remove_stars_step_opens_its_stars_like_applying_it_by_hand() {
    let root = folder("paste");
    let documents = Documents::new().unwrap();
    let source = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    split(&documents, source);
    assert_eq!(documents.len(), 2);
    assert_eq!(
        documents.workspace(source).unwrap().copy_steps(&[1]),
        1,
        "the step is copied"
    );
    let target = id(&documents.open(&sky_file(&root, "m31.fits")).unwrap());

    let (count, opened) = documents.paste_steps(target).unwrap();

    assert_eq!(count, 1);
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].document.name, "m31 – Stars");
    assert_eq!(documents.len(), 4);
    assert_eq!(documents.active_id(), Some(target));
    assert!(
        pixels_of(&documents, id(&opened[0]))
            .iter()
            .any(|value| *value > 0.3)
    );
}

#[test]
fn the_live_preview_of_recombine_stars_runs_on_the_shrunk_images() {
    let root = folder("preview");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let stars = split(&documents, original);

    documents
        .start_preview(
            original,
            RECOMBINE,
            recombine(&stars.document.name),
            StepMask::none(),
            &chosen(id(&stars)),
        )
        .unwrap();

    let workspace = documents.workspace(original).unwrap();
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let preview = workspace.snapshot().preview;
        if preview.status == PreviewStatus::Failed {
            panic!("the preview failed: {:?}", preview.error);
        }
        if preview.has_picture {
            break;
        }
        assert!(Instant::now() < until, "no preview picture");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn an_edit_project_that_recombines_finds_the_stars_among_the_open_windows() {
    let root = folder("edit-project");
    let documents = Documents::new().unwrap();
    let original = id(&documents.open(&sky_file(&root, "m45.fits")).unwrap());
    let before = pixels_of(&documents, original);
    let stars = split(&documents, original);
    let starless = pixels_of(&documents, original);
    documents
        .apply(
            original,
            RECOMBINE,
            recombine(&stars.document.name),
            StepMask::none(),
            &chosen(id(&stars)),
        )
        .unwrap();
    let package = root.join("m45.sidereaedit");
    documents
        .save_edit_project(original, &package, None)
        .unwrap();

    // With the stars window open again the steps replay: the stars are found by name.
    let reopened = Documents::new().unwrap();
    reopened
        .open_image(
            documents
                .workspace(id(&stars))
                .unwrap()
                .session()
                .current_image()
                .unwrap()
                .as_ref()
                .clone(),
            &stars.document.name,
        )
        .unwrap();
    let (opened, failure) = reopened.open_edit_project(&package, None).unwrap();
    assert_eq!(failure, None);
    assert_stars_are_back(&pixels_of(&reopened, id(&opened)), &starless, &before);

    // Without it the window opens with the steps before the one that needs it, and the reason names the image.
    let alone = Documents::new().unwrap();
    let (opened, failure) = alone.open_edit_project(&package, None).unwrap();
    let failure = failure.expect("the stars window is not open");
    assert!(
        failure.contains("m45 – Stars") && failure.contains("is not open"),
        "{failure}"
    );
    assert_eq!(
        alone
            .workspace(id(&opened))
            .unwrap()
            .snapshot()
            .history
            .len(),
        1
    );
}
