//! Swift: `GradientRemovalModule`.

use crate::l10n::tr;
use stack_core::{
    ImageBuffer, ModuleCategory, ModuleError, ParameterDescriptor, ParameterOption,
    ParameterValues, ProcessingModule, median,
};

const SAMPLES: &str = "samples";
const DEGREE: &str = "degree";
const TOLERANCE: &str = "tolerance";
const MODE: &str = "mode";
const SUBTRACT: &str = "subtract";
const DIVIDE: &str = "divide";

/// A model that follows more than this many sigma of scatter is not background: boxes whose residual to the fit is
/// larger are dropped and the fit is repeated, at most `CLIPPING_ROUNDS` times.
const CLIPPING_SIGMA: f32 = 3.0;
const CLIPPING_ROUNDS: usize = 2;
/// Divide mode never divides by less than this fraction of the model's median, so a polynomial dipping towards zero in
/// a far corner cannot blow pixels up.
const MINIMUM_DIVISOR_FRACTION: f32 = 0.01;
/// Scale factor that turns a MAD into the sigma of a normal distribution.
const MAD_TO_SIGMA: f32 = 1.4826;

/// The exponent pairs (i, j) of the basis functions P_i(u) * P_j(v) with i + j <= degree.
type Terms = Vec<(usize, usize)>;

/// Removes a smooth background gradient (light pollution, vignetting, moonlight): it measures the background in a
/// regular grid of boxes, fits a low-degree 2-D polynomial through the boxes that show only sky, and subtracts it from
/// or divides it out of the image. The median level of the model is added back, so the overall background brightness
/// stays where it was.
///
/// Method: the background-mesh idea of Bertin & Arnouts, "SExtractor: Software for source extraction", A&AS 117, 393
/// (1996) - robust (median) estimates per mesh cell, outlying cells dropped. Siderea's own choice is to fit a
/// polynomial surface through the cell values instead of interpolating the mesh.
pub struct GradientRemovalModule {
    parameters: Vec<ParameterDescriptor>,
}

impl GradientRemovalModule {
    pub const ID: &'static str = "builtin.gradient-removal";

    pub fn new() -> GradientRemovalModule {
        GradientRemovalModule {
            parameters: vec![
                ParameterDescriptor::number(SAMPLES, "Samples per side", 4.0, 32.0, 12.0).step(1.0),
                ParameterDescriptor::number(DEGREE, "Polynomial degree", 1.0, 4.0, 2.0).step(1.0),
                ParameterDescriptor::number(TOLERANCE, "Rejection tolerance", 0.5, 5.0, 2.0)
                    .step(0.1),
                ParameterDescriptor::choice(
                    MODE,
                    "Correction",
                    vec![
                        ParameterOption::new(SUBTRACT, "Subtract"),
                        ParameterOption::new(DIVIDE, "Divide"),
                    ],
                    SUBTRACT,
                ),
            ],
        }
    }
}

impl Default for GradientRemovalModule {
    fn default() -> GradientRemovalModule {
        GradientRemovalModule::new()
    }
}

fn too_few_samples() -> ModuleError {
    ModuleError::InvalidParameter {
        id: SAMPLES.to_string(),
        reason: tr(
            "Too few background samples are left for this polynomial degree. Increase the samples per side, raise the tolerance or lower the degree.",
        ),
    }
}

/// Median and MAD of NaN-free values, as `ImageBuffer.channelStatistics()` gives them for a one-row image.
fn median_and_mad(values: &[f32]) -> (f32, f32) {
    let mut sorted = values.to_vec();
    let Some(center) = median(&mut sorted) else {
        return (0.0, 0.0);
    };
    for value in &mut sorted {
        *value = (*value - center).abs();
    }
    (center, median(&mut sorted).unwrap_or(0.0))
}

/// The median of every box of the grid, per channel (`values[channel][box]`, NaN when the box has no data), and the box
/// positions in model coordinates (-1...1 over the image). A pixel counts for a box when it has data in every channel,
/// and the position is the centroid of those pixels, so a box cut by a NaN border is not attributed to its geometric
/// center.
struct BoxMeasurements {
    values: Vec<Vec<f32>>,
    u: Vec<f64>,
    v: Vec<f64>,
}

impl BoxMeasurements {
    fn count(&self) -> usize {
        self.u.len()
    }
}

fn measure_boxes(image: &ImageBuffer, columns: usize, rows: usize) -> BoxMeasurements {
    let (width, height) = (image.width(), image.height());
    let per_channel = image.pixels_per_channel();
    let pixels = image.pixels();
    let mut measurements = BoxMeasurements {
        values: vec![Vec::new(); image.channel_count()],
        u: Vec::new(),
        v: Vec::new(),
    };
    let mut offsets = Vec::new();
    let mut scratch = Vec::new();
    for row in 0..rows {
        let y0 = row * height / rows;
        let y1 = (row + 1) * height / rows;
        for column in 0..columns {
            let x0 = column * width / columns;
            let x1 = (column + 1) * width / columns;
            offsets.clear();
            let mut sum_x = 0.0_f64;
            let mut sum_y = 0.0_f64;
            for y in y0..y1 {
                for x in x0..x1 {
                    let offset = y * width + x;
                    if (0..image.channel_count())
                        .any(|channel| pixels[channel * per_channel + offset].is_nan())
                    {
                        continue;
                    }
                    offsets.push(offset);
                    sum_x += x as f64;
                    sum_y += y as f64;
                }
            }
            let count = offsets.len().max(1) as f64;
            measurements
                .u
                .push((sum_x / count + 0.5) / width as f64 * 2.0 - 1.0);
            measurements
                .v
                .push((sum_y / count + 0.5) / height as f64 * 2.0 - 1.0);
            for channel in 0..image.channel_count() {
                scratch.clear();
                scratch.extend(
                    offsets
                        .iter()
                        .map(|&offset| pixels[channel * per_channel + offset]),
                );
                measurements.values[channel].push(median(&mut scratch).unwrap_or(f32::NAN));
            }
        }
    }
    measurements
}

fn terms(degree: usize) -> Terms {
    (0..=degree)
        .flat_map(|total| (0..=total).map(move |j| (total - j, j)))
        .collect()
}

/// P_0(x) ... P_degree(x), the Legendre polynomials, by the recurrence (n + 1) P_{n+1} = (2n + 1) x P_n - n P_{n-1}.
fn legendre(x: f64, degree: usize) -> Vec<f64> {
    let mut values = vec![1.0; degree + 1];
    if degree < 1 {
        return values;
    }
    values[1] = x;
    for n in 1..degree {
        values[n + 1] =
            ((2 * n + 1) as f64 * x * values[n] - n as f64 * values[n - 1]) / (n + 1) as f64;
    }
    values
}

fn degree_of(terms: &Terms) -> usize {
    terms.last().map_or(0, |&(i, j)| i + j)
}

fn evaluate(coefficients: &[f64], terms: &Terms, u: f64, v: f64) -> f64 {
    let degree = degree_of(terms);
    let pu = legendre(u, degree);
    let pv = legendre(v, degree);
    let mut sum = 0.0;
    for (index, &(i, j)) in terms.iter().enumerate() {
        sum += coefficients[index] * pu[i] * pv[j];
    }
    sum
}

/// Least-squares coefficients per channel through the accepted boxes, from the normal equations.
fn fit(
    boxes: &BoxMeasurements,
    accepted: &[bool],
    terms: &Terms,
) -> Result<Vec<Vec<f64>>, ModuleError> {
    let degree = degree_of(terms);
    let size = terms.len();
    let channels = boxes.values.len();
    let mut matrix = vec![0.0_f64; size * size];
    let mut right = vec![vec![0.0_f64; size]; channels];
    for box_index in (0..boxes.count()).filter(|&index| accepted[index]) {
        let pu = legendre(boxes.u[box_index], degree);
        let pv = legendre(boxes.v[box_index], degree);
        let basis: Vec<f64> = terms.iter().map(|&(i, j)| pu[i] * pv[j]).collect();
        for row in 0..size {
            for column in 0..size {
                matrix[row * size + column] += basis[row] * basis[column];
            }
            for (sums, values) in right.iter_mut().zip(&boxes.values) {
                sums[row] += basis[row] * f64::from(values[box_index]);
            }
        }
    }
    // Boxes on a grid with too few distinct positions per axis leave the system singular.
    solve(&matrix, size, right).ok_or_else(too_few_samples)
}

/// Solves `matrix * x = right[k]` for every right-hand side by Gaussian elimination with partial pivoting. `None` when
/// the matrix is singular.
fn solve(matrix: &[f64], size: usize, right: Vec<Vec<f64>>) -> Option<Vec<Vec<f64>>> {
    let mut a = matrix.to_vec();
    let mut b = right;
    let scale = matrix
        .iter()
        .fold(0.0_f64, |largest, value| largest.max(value.abs()));
    if scale <= 0.0 {
        return None;
    }
    for column in 0..size {
        let mut pivot = column;
        for row in (column + 1)..size {
            if a[row * size + column].abs() > a[pivot * size + column].abs() {
                pivot = row;
            }
        }
        if a[pivot * size + column].abs() <= 1e-10 * scale {
            return None;
        }
        if pivot != column {
            for k in 0..size {
                a.swap(column * size + k, pivot * size + k);
            }
            for solution in &mut b {
                solution.swap(column, pivot);
            }
        }
        for row in (column + 1)..size {
            let factor = a[row * size + column] / a[column * size + column];
            if factor == 0.0 {
                continue;
            }
            for k in column..size {
                a[row * size + k] -= factor * a[column * size + k];
            }
            for solution in &mut b {
                solution[row] -= factor * solution[column];
            }
        }
    }
    for solution in &mut b {
        for row in (0..size).rev() {
            let mut sum = solution[row];
            for k in (row + 1)..size {
                sum -= a[row * size + k] * solution[k];
            }
            solution[row] = sum / a[row * size + row];
        }
    }
    Some(b)
}

/// The model at every pixel center. Per row the polynomial is collapsed to one coefficient per P_i(u), so a pixel
/// costs `degree + 1` multiplications.
fn model(
    coefficients: &[f64],
    terms: &Terms,
    degree: usize,
    width: usize,
    height: usize,
) -> Vec<f32> {
    let column_basis: Vec<Vec<f64>> = (0..width)
        .map(|x| legendre((x as f64 + 0.5) / width as f64 * 2.0 - 1.0, degree))
        .collect();
    let mut model = vec![0.0_f32; width * height];
    let mut per_row = vec![0.0_f64; degree + 1];
    for y in 0..height {
        let pv = legendre((y as f64 + 0.5) / height as f64 * 2.0 - 1.0, degree);
        per_row.fill(0.0);
        for (index, &(i, j)) in terms.iter().enumerate() {
            per_row[i] += coefficients[index] * pv[j];
        }
        for x in 0..width {
            let mut sum = 0.0_f64;
            for (i, &coefficient) in per_row.iter().enumerate() {
                sum += coefficient * column_basis[x][i];
            }
            model[y * width + x] = sum as f32;
        }
    }
    model
}

impl ProcessingModule for GradientRemovalModule {
    fn id(&self) -> &str {
        Self::ID
    }

    fn name(&self) -> &str {
        "Gradient Removal"
    }

    fn category(&self) -> ModuleCategory {
        ModuleCategory::Detail
    }

    fn icon(&self) -> &str {
        "bg"
    }

    fn parameters(&self) -> &[ParameterDescriptor] {
        &self.parameters
    }

    fn apply(
        &self,
        image: &ImageBuffer,
        parameters: &ParameterValues,
    ) -> Result<ImageBuffer, ModuleError> {
        // The Bayer filter pattern would be read as a background texture and the channels of a mosaic mixed up.
        if image.channel_count() == 1 && image.metadata.bayer_pattern.is_some() {
            return Err(ModuleError::InvalidParameter {
                id: MODE.to_string(),
                reason: tr(
                    "The image is an undebayered mosaic; its color pattern would be taken for background. Debayer it first.",
                ),
            });
        }
        if image.pixels_per_channel() == 0 {
            return Ok(image.clone());
        }

        let divide = parameters.choice(MODE)? == DIVIDE;
        // A value below the parameter range cannot be a sample count or degree; clamping keeps it an error below.
        let requested_samples = parameters.number(SAMPLES)?.round().max(0.0) as usize;
        let requested_degree = parameters.number(DEGREE)?.round().max(0.0) as usize;
        let tolerance = parameters.number(TOLERANCE)? as f32;

        // The grid cannot have more boxes than pixels. On an image smaller than the grid the polynomial is lowered to
        // what the boxes can carry (a 2 x 1 image gets a constant model) instead of failing; on a large image a degree
        // the grid is too coarse for is the user's choice and an error.
        let columns = requested_samples.min(image.width());
        let rows = requested_samples.min(image.height());
        if requested_samples <= requested_degree {
            return Err(too_few_samples());
        }
        let degree = requested_degree.min(columns - 1).min(rows - 1);

        let boxes = measure_boxes(image, columns, rows);
        let terms = terms(degree);

        // A box counts only when every channel has data in it and none of them shows an object.
        let mut accepted: Vec<bool> = (0..boxes.count())
            .map(|index| boxes.values.iter().all(|values| !values[index].is_nan()))
            .collect();
        for channel_values in &boxes.values {
            let usable: Vec<f32> = channel_values
                .iter()
                .zip(&accepted)
                .filter(|&(_, &keep)| keep)
                .map(|(&value, _)| value)
                .collect();
            if usable.is_empty() {
                return Err(too_few_samples());
            }
            let (center, mad) = median_and_mad(&usable);
            let limit: f32 = center + tolerance * MAD_TO_SIGMA * mad;
            for (index, &value) in channel_values.iter().enumerate() {
                if value > limit {
                    accepted[index] = false;
                }
            }
        }
        if accepted.iter().filter(|&&keep| keep).count() < terms.len() {
            return Err(too_few_samples());
        }

        // Fit, then drop boxes that sit far from the fit in any channel and fit again.
        let mut coefficients = fit(&boxes, &accepted, &terms)?;
        for _ in 0..CLIPPING_ROUNDS {
            let mut next = accepted.clone();
            for (channel, channel_values) in boxes.values.iter().enumerate() {
                let mut residuals = vec![f32::NAN; channel_values.len()];
                for index in (0..channel_values.len()).filter(|&index| accepted[index]) {
                    let modeled: f64 = evaluate(
                        &coefficients[channel],
                        &terms,
                        boxes.u[index],
                        boxes.v[index],
                    );
                    residuals[index] = channel_values[index] - modeled as f32;
                }
                let usable: Vec<f32> = residuals
                    .iter()
                    .copied()
                    .filter(|residual| !residual.is_nan())
                    .collect();
                let (center, mad) = median_and_mad(&usable);
                // The floor keeps rounding noise from being clipped when the data fit almost exactly.
                let limit = (CLIPPING_SIGMA * MAD_TO_SIGMA * mad).max(1e-6);
                for (index, &residual) in residuals.iter().enumerate() {
                    if !residual.is_nan() && (residual - center).abs() > limit {
                        next[index] = false;
                    }
                }
            }
            if next == accepted || next.iter().filter(|&&keep| keep).count() < terms.len() {
                break;
            }
            accepted = next;
            coefficients = fit(&boxes, &accepted, &terms)?;
        }

        let mut result = image.clone();
        for (channel, channel_coefficients) in coefficients.iter().enumerate() {
            let model = model(
                channel_coefficients,
                &terms,
                degree,
                image.width(),
                image.height(),
            );
            let range = image.channel_range(channel);
            let source = &image.pixels()[range.clone()];
            let mut valid: Vec<f32> = model
                .iter()
                .zip(source)
                .filter(|&(_, pixel)| !pixel.is_nan())
                .map(|(&modeled, _)| modeled)
                .collect();
            let level = median(&mut valid).unwrap_or(0.0);
            let target = &mut result.pixels_mut()[range];
            if divide {
                if level.is_nan() || level <= 0.0 {
                    return Err(ModuleError::InvalidParameter {
                        id: MODE.to_string(),
                        reason: tr(
                            "The background is not brighter than zero, so it cannot be divided out. Use Subtract instead.",
                        ),
                    });
                }
                let floor = level * MINIMUM_DIVISOR_FRACTION;
                for ((out, &pixel), &modeled) in target.iter_mut().zip(source).zip(&model) {
                    *out = pixel / modeled.max(floor) * level;
                }
            } else {
                for ((out, &pixel), &modeled) in target.iter_mut().zip(source).zip(&model) {
                    *out = pixel - modeled + level;
                }
            }
        }
        Ok(result)
    }
}
