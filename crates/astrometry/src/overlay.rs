//! Swift: `OverlayObject`, `OverlayStar` and `SkyOverlay` (`Overlay/SkyOverlay.swift`). What a solved image shows: the
//! deep-sky objects and named stars inside the frame, as pixel geometry for the overlay.
//!
//! Pure geometry (no drawing, no UI): the app draws the shapes and places the labels with [`crate::label_placer`] in view
//! space. All positions and sizes are in the pixel space of the image (0-based, rows top-down, the centre of the top-left
//! pixel at (0, 0), as `Wcs` and the star detector have it).

use stack_core::SkyCoordinate;
use stack_core::wcs::Wcs;

use crate::deep_sky::{DeepSkyCatalog, DeepSkyObject, DeepSkyType};
use crate::label_placer::{LabelMetrics, LabelRequest, OverlayRect};
use crate::named_stars::NamedStarCatalog;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// An outline with the object's size and orientation.
    Ellipse,
    /// A cross, for an object too small to draw as an outline.
    Cross,
}

/// A deep-sky object in a solved image: where it is, how it is drawn and how it is called.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayObject {
    /// The catalog designation ("NGC 1976"); unique.
    pub id: String,
    /// "M 42" for a Messier object, else the designation.
    pub short_designation: String,
    /// The common name for the language ("Orionnebel"), `None` for an object that has none.
    pub name: Option<String>,
    /// "M 42 · Orionnebel", or just "NGC 1977" without a name.
    pub label: String,
    pub kind: DeepSkyType,
    pub sky: SkyCoordinate,
    pub constellation: Option<String>,
    pub magnitude: Option<f64>,
    /// The apparent size from the catalog, in arcminutes.
    pub major_axis_arcmin: Option<f64>,
    pub minor_axis_arcmin: Option<f64>,
    pub shape: Shape,
    pub x: f64,
    pub y: f64,
    /// The half axes in pixels. Equal for a circle and for a cross (where they are tiny and only tell the size).
    pub semi_major: f64,
    pub semi_minor: f64,
    /// The direction of the major axis in the image in radians: `atan2(dy, dx)` with y running down, so a positive angle
    /// turns clockwise on screen.
    pub angle: f64,
    /// Higher is more prominent (brighter, bigger, well known); decides the order in the list and who gets a label first.
    pub prominence: f64,
}

impl OverlayObject {
    /// Half the width of the ellipse's bounding box.
    pub fn half_extent_x(&self) -> f64 {
        (self.semi_major * self.semi_major * self.angle.cos() * self.angle.cos()
            + self.semi_minor * self.semi_minor * self.angle.sin() * self.angle.sin())
        .sqrt()
    }

    /// Half the height of the ellipse's bounding box.
    pub fn half_extent_y(&self) -> f64 {
        (self.semi_major * self.semi_major * self.angle.sin() * self.angle.sin()
            + self.semi_minor * self.semi_minor * self.angle.cos() * self.angle.cos())
        .sqrt()
    }
}

/// A star with an IAU name in a solved image.
#[derive(Debug, Clone, PartialEq)]
pub struct OverlayStar {
    pub id: String,
    /// The name for the language ("Alnitak"; "Polarstern").
    pub name: String,
    /// The Bayer or Flamsteed designation with the constellation ("ζ Ori").
    pub designation: Option<String>,
    /// "Alnitak · ζ Ori".
    pub label: String,
    pub sky: SkyCoordinate,
    pub constellation: String,
    pub magnitude: f64,
    pub x: f64,
    pub y: f64,
    pub prominence: f64,
}

/// The rules that keep a crowded field readable.
#[derive(Debug, Clone, PartialEq)]
pub struct SkyOverlayOptions {
    /// An object with a major axis (full length) under this many pixels is drawn as a cross, not an outline.
    pub cross_below_pixels: f64,
    /// A deep-sky object is listed when it has a Messier number or a common name, or its magnitude is at most this, or (no
    /// magnitude) its major axis is at least `minimum_unmeasured_arcmin`, or its major axis is at least
    /// `big_object_field_fraction` of the field's shorter side (a faint nebula that fills the frame is still what the frame
    /// shows).
    pub faintest_magnitude: f64,
    pub minimum_unmeasured_arcmin: f64,
    pub big_object_field_fraction: f64,
    /// At most this many deep-sky objects and named stars, the most prominent first.
    pub maximum_objects: usize,
    pub maximum_stars: usize,
}

impl Default for SkyOverlayOptions {
    fn default() -> SkyOverlayOptions {
        SkyOverlayOptions {
            cross_below_pixels: 6.0,
            faintest_magnitude: 14.0,
            minimum_unmeasured_arcmin: 3.0,
            big_object_field_fraction: 0.1,
            maximum_objects: 60,
            maximum_stars: 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SkyOverlay {
    pub width: usize,
    pub height: usize,
    pub objects: Vec<OverlayObject>,
    pub stars: Vec<OverlayStar>,
}

impl SkyOverlay {
    /// The deep-sky objects and named stars inside an image of `width` x `height` pixels with the solution `wcs`.
    ///
    /// A deep-sky object counts when its outline (or, for a cross, its centre) touches the image, so an object that
    /// straddles the border stays. Common names follow `language_code` ("de" prefers the German name); the leading "the"
    /// some English names carry is dropped. The prominence is `(16 - magnitude) + 2 log10(major axis in arcminutes) + 3 for
    /// a Messier object + 1.5 for a named one`, with magnitude 13 and 0.5' for the missing values. A named star's is
    /// `12 - magnitude`.
    pub fn make(
        wcs: &Wcs,
        width: usize,
        height: usize,
        deep_sky: &DeepSkyCatalog,
        named_stars: &NamedStarCatalog,
        language_code: &str,
        options: &SkyOverlayOptions,
    ) -> SkyOverlay {
        let empty = SkyOverlay {
            width,
            height,
            objects: Vec::new(),
            stars: Vec::new(),
        };
        let center = wcs.center(width, height);
        let scale = wcs.pixel_scale();
        if !(scale > 0.0 && width > 0 && height > 0) {
            return empty;
        }
        let field = wcs.field_size(width, height);
        // Half the diagonal of the field, with a few percent for the projection's curvature.
        let radius = (field.0 * field.0 + field.1 * field.1).sqrt() / 2.0 * 1.1 + 0.05;
        let shorter_side_arcmin = field.0.min(field.1) * 60.0;
        let image = OverlayRect::new(-0.5, -0.5, width as f64, height as f64);

        let mut objects: Vec<OverlayObject> = Vec::new();
        for object in &deep_sky.objects {
            let extent_degrees = object.major_axis_arcmin.unwrap_or(0.0) / 120.0;
            let sky = SkyCoordinate::new(object.ra_degrees, object.dec_degrees);
            if sky.angular_separation(&center) > radius + extent_degrees {
                continue;
            }
            if !is_listed(object, shorter_side_arcmin, options) {
                continue;
            }
            if let Some(built) = overlay_object(object, sky, wcs, &image, language_code, options) {
                objects.push(built);
            }
        }
        objects.sort_by(|a, b| {
            b.prominence
                .partial_cmp(&a.prominence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        objects.truncate(options.maximum_objects);

        let mut stars: Vec<OverlayStar> = Vec::new();
        for star in &named_stars.stars {
            let sky = SkyCoordinate::new(star.ra_degrees, star.dec_degrees);
            if sky.angular_separation(&center) > radius {
                continue;
            }
            let Some(pixel) = wcs.pixel(sky) else {
                continue;
            };
            if !image.contains_point(pixel.x, pixel.y) {
                continue;
            }
            let name = star.display_name(language_code);
            let label = match &star.designation {
                Some(designation) => format!("{name} · {designation}"),
                None => name.clone(),
            };
            stars.push(OverlayStar {
                id: star.name.clone(),
                name,
                designation: star.designation.clone(),
                label,
                sky,
                constellation: star.constellation.clone(),
                magnitude: star.magnitude,
                x: pixel.x,
                y: pixel.y,
                prominence: 12.0 - star.magnitude,
            });
        }
        stars.sort_by(|a, b| {
            b.prominence
                .partial_cmp(&a.prominence)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        stars.truncate(options.maximum_stars);
        SkyOverlay {
            width,
            height,
            objects,
            stars,
        }
    }

    /// The pixel position of the marker with this id: an object's designation, or `star:` and a star's name (the ids of the
    /// label requests and of the image content's rows). `None` for an id the overlay does not have.
    pub fn position_of_marker(&self, id: &str) -> Option<(f64, f64)> {
        if let Some(name) = id.strip_prefix("star:") {
            return self.stars.iter().find(|s| s.id == name).map(|s| (s.x, s.y));
        }
        self.objects.iter().find(|o| o.id == id).map(|o| (o.x, o.y))
    }

    /// The label requests of the overlay's markers in view space, for `label_placer::place`. `marker_minimum_half_size` is
    /// the smallest half size a marker is drawn with (a cross or a ring is never smaller), so the label keeps clear of it at
    /// any zoom. The placement belongs in view space because the labels keep their size when the image is scaled; call this
    /// again with the new transform whenever the zoom or the view's size changes.
    pub fn label_requests(
        &self,
        transform: ViewTransform,
        metrics: LabelMetrics,
        marker_minimum_half_size: f64,
    ) -> Vec<LabelRequest> {
        let mut requests = Vec::new();
        for object in &self.objects {
            let anchor = transform.point(object.x, object.y);
            let (half_width, half_height) = if object.shape == Shape::Cross {
                (marker_minimum_half_size, marker_minimum_half_size)
            } else {
                (
                    (object.half_extent_x() * transform.scale).max(marker_minimum_half_size),
                    (object.half_extent_y() * transform.scale).max(marker_minimum_half_size),
                )
            };
            requests.push(LabelRequest {
                id: object.id.clone(),
                anchor_x: anchor.0,
                anchor_y: anchor.1,
                marker_half_width: half_width,
                marker_half_height: half_height,
                width: metrics.width_of(&object.label),
                height: metrics.height,
                priority: object.prominence,
            });
        }
        for star in &self.stars {
            let anchor = transform.point(star.x, star.y);
            requests.push(LabelRequest {
                id: format!("star:{}", star.id),
                anchor_x: anchor.0,
                anchor_y: anchor.1,
                marker_half_width: marker_minimum_half_size,
                marker_half_height: marker_minimum_half_size,
                width: metrics.width_of(&star.label),
                height: metrics.height,
                priority: star.prominence,
            });
        }
        requests
    }
}

/// Where the image sits in the view that draws it: a pixel (x, y) is at `origin_x + (x + 0.5) * scale`,
/// `origin_y + (y + 0.5) * scale` (pixel centres at integer coordinates, like the star circles).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewTransform {
    pub scale: f64,
    pub origin_x: f64,
    pub origin_y: f64,
}

impl ViewTransform {
    pub fn new(scale: f64) -> ViewTransform {
        ViewTransform {
            scale,
            origin_x: 0.0,
            origin_y: 0.0,
        }
    }

    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        (
            self.origin_x + (x + 0.5) * self.scale,
            self.origin_y + (y + 0.5) * self.scale,
        )
    }
}

// MARK: Names

/// The common name of `object` for the language, without a leading "the"; `None` when it has none.
pub fn common_name(object: &DeepSkyObject, language_code: &str) -> Option<String> {
    let name = object.display_name(language_code);
    if name == object.short_designation() {
        return None;
    }
    for article in ["the ", "The "] {
        if let Some(rest) = name.strip_prefix(article) {
            return Some(rest.to_string());
        }
    }
    Some(name)
}

// MARK: Selection

fn is_listed(
    object: &DeepSkyObject,
    shorter_side_arcmin: f64,
    options: &SkyOverlayOptions,
) -> bool {
    if object.messier.is_some() || object.english_name.is_some() || object.german_name.is_some() {
        return true;
    }
    match object.magnitude {
        Some(magnitude) => {
            if magnitude <= options.faintest_magnitude {
                return true;
            }
        }
        None => {
            if let Some(major) = object.major_axis_arcmin
                && major >= options.minimum_unmeasured_arcmin
            {
                return true;
            }
        }
    }
    if let Some(major) = object.major_axis_arcmin
        && shorter_side_arcmin > 0.0
        && major >= options.big_object_field_fraction * shorter_side_arcmin
    {
        return true;
    }
    false
}

fn prominence(object: &DeepSkyObject, named: bool) -> f64 {
    let magnitude = object.magnitude.unwrap_or(13.0);
    let major = object.major_axis_arcmin.unwrap_or(0.5).max(0.1);
    (16.0 - magnitude)
        + 2.0 * major.log10()
        + if object.messier.is_some() { 3.0 } else { 0.0 }
        + if named { 1.5 } else { 0.0 }
}

// MARK: Geometry

fn overlay_object(
    object: &DeepSkyObject,
    sky: SkyCoordinate,
    wcs: &Wcs,
    image: &OverlayRect,
    language_code: &str,
    options: &SkyOverlayOptions,
) -> Option<OverlayObject> {
    let center = wcs.pixel(sky)?;
    let scale = wcs.pixel_scale();
    // Arcminutes to the half axis in pixels: 60 arcseconds per arcminute, halved, over the arcseconds per pixel.
    let semi_axis = |arcmin: f64| arcmin * 30.0 / scale;
    let major = object.major_axis_arcmin.map_or(0.0, semi_axis);
    let minor = object.minor_axis_arcmin.map_or(major, semi_axis);

    let mut semi_major = major;
    let mut semi_minor = minor.min(major);
    let mut angle = 0.0;
    let direction = object
        .position_angle_degrees
        .filter(|_| semi_major > semi_minor)
        .and_then(|position| pixel_direction(position, sky, wcs));
    if let Some((dx, dy)) = direction {
        angle = dy.atan2(dx);
    } else if semi_major > semi_minor {
        // Without a position angle the axes cannot be oriented: a circle of the mean half axis.
        semi_major = (semi_major + semi_minor) / 2.0;
        semi_minor = semi_major;
    }

    let shape = if 2.0 * semi_major < options.cross_below_pixels {
        Shape::Cross
    } else {
        Shape::Ellipse
    };
    let mut built = OverlayObject {
        id: object.designation.clone(),
        short_designation: object.short_designation(),
        name: None,
        label: String::new(),
        kind: object.kind,
        sky,
        constellation: object.constellation.clone(),
        magnitude: object.magnitude,
        major_axis_arcmin: object.major_axis_arcmin,
        minor_axis_arcmin: object.minor_axis_arcmin,
        shape,
        x: center.x,
        y: center.y,
        semi_major,
        semi_minor,
        angle,
        prominence: 0.0,
    };
    match shape {
        Shape::Cross => {
            if !image.contains_point(center.x, center.y) {
                return None;
            }
        }
        Shape::Ellipse => {
            let bounding_box = OverlayRect::new(
                center.x - built.half_extent_x(),
                center.y - built.half_extent_y(),
                2.0 * built.half_extent_x(),
                2.0 * built.half_extent_y(),
            );
            if !bounding_box.intersects(image) {
                return None;
            }
        }
    }
    let name = common_name(object, language_code);
    built.label = match &name {
        Some(name) => format!("{} · {name}", object.short_designation()),
        None => object.short_designation(),
    };
    built.prominence = prominence(object, name.is_some());
    built.name = name;
    Some(built)
}

/// The direction in the image (pixels, y down) of the sky direction with position angle `degrees` (from north through
/// east) at `sky`. Found by walking a few arcseconds along that direction and asking the WCS, so rotation, mirroring and
/// the projection's curvature are all included.
pub fn pixel_direction(position_angle: f64, sky: SkyCoordinate, wcs: &Wcs) -> Option<(f64, f64)> {
    let step = 20.0 / 3600.0;
    let radians = position_angle.to_radians();
    let cos_dec = sky.dec.to_radians().cos().max(1e-6);
    let target = SkyCoordinate::new(
        sky.ra + step * radians.sin() / cos_dec,
        sky.dec + step * radians.cos(),
    );
    let start = wcs.pixel(sky)?;
    let end = wcs.pixel(target)?;
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    (dx != 0.0 || dy != 0.0).then_some((dx, dy))
}
