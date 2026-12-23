//! Swift: `IntegrationStep`. Combines aligned frames into one low-noise image: per pixel a sigma-clipped mean, so satellites,
//! planes and hot pixels drop out. The same step builds master frames from calibration frames, then without normalization.
//!
//! Frames are read from disk in blocks of rows instead of all at once, so the memory use of the combining pass is bounded by
//! `memory_budget` and not by the number of frames. Only FITS frames are supported (row-range reading). Frames whose size or
//! channel count differs from the first readable frame are skipped.
//!
//! The normalization statistics (pass 1, only with `normalizes`) are not bounded by `memory_budget`: they read one whole frame at
//! a time, at most `max_concurrent_frames` of them at once.
//!
//! Conventions: a pixel that is NaN in every frame (no data anywhere) becomes `empty_value` in the image and 0 in the rejection
//! map. The rejection map's denominator is always the number of integrated frames, NaN frames included: a value is the share of
//! all frames that were rejected, not of the frames that had data at that pixel.

use crate::l10n::{tr, tr_en, tr_log};
use std::ops::Range;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use stack_core::{ChannelStatistics, ImageBuffer, parallel};
use stack_io::{FitsImageInfo, FitsReader, ImageFileError, ImageReader};

use crate::alignment_report::FrameNormalization;
use crate::cancellation::CancellationFlag;
use crate::error::StackingError;
use crate::log_text::LogText;
use crate::sigma_clipping::{LANES, SigmaClipping, SortingNetwork};
use crate::step::{
    FrameRejection, StackingContext, StackingEvent, StackingStep, StepLabel, StepName, StepVariant,
};

/// The integrated image of a stack, plus, if requested, how much was thrown away at each pixel.
#[derive(Debug, Clone)]
pub struct IntegrationResult {
    pub image: ImageBuffer,
    /// Same size and channels as `image`; each value is the fraction (0...1) of the frames rejected there.
    pub rejection_map: Option<ImageBuffer>,
    /// Per integrated frame, in integration order, how many values were rejected on each side. A value without data (NaN) is
    /// never counted. Divided by the frame's width x height x channels, this is the share of its samples.
    pub rejections: Vec<FrameRejection>,
    /// One channel, same size as `image`: the share (0...1) of the integrated frames that had data at each pixel. Only with
    /// `makes_coverage`.
    pub coverage: Option<ImageBuffer>,
}

#[derive(Debug, Clone)]
pub struct IntegrationStep {
    /// Tells this integration apart from those of other lights (the filter); `None` when there is just one.
    pub set: Option<String>,
    /// The stack variant whose lights these are; `None` for the project's own.
    pub variant: Option<StepVariant>,
    pub clipping: SigmaClipping,
    /// Match background (median) and spread (MAD) of every frame to the first one before combining, so frames taken under a
    /// changing sky still agree. Off for calibration frames, which must keep their absolute level.
    pub normalizes: bool,
    pub makes_rejection_map: bool,
    /// What a pixel without data in every frame becomes in the image. 0 for a plain stack; a tile of a mosaic uses NaN so its
    /// empty border is not taken for black sky.
    pub empty_value: f32,
    /// Whether the result carries `coverage`: per pixel the share of the frames that had data there.
    pub makes_coverage: bool,
    /// Bytes the frame blocks may occupy; decides how many rows are integrated at a time (at least one).
    pub memory_budget: usize,
    /// The integration is cut into at least this many blocks of rows (fewer for an image with fewer rows).
    pub minimum_blocks: usize,
}

impl Default for IntegrationStep {
    fn default() -> IntegrationStep {
        IntegrationStep {
            set: None,
            variant: None,
            clipping: SigmaClipping::default(),
            normalizes: true,
            makes_rejection_map: false,
            empty_value: 0.0,
            makes_coverage: false,
            memory_budget: IntegrationStep::default_memory_budget(),
            minimum_blocks: 24,
        }
    }
}

impl IntegrationStep {
    /// An eighth of the physical memory.
    pub fn default_memory_budget() -> usize {
        usize::try_from(physical_memory_bytes() / 8).unwrap_or(usize::MAX)
    }
}

impl StackingStep for IntegrationStep {
    type Output = IntegrationResult;

    fn id(&self) -> String {
        StepLabel::id(
            "integrate",
            self.set.as_deref(),
            None,
            self.variant.as_ref().map(|variant| variant.tag.as_str()),
        )
    }

    fn name(&self) -> String {
        StepLabel::name(
            &tr("Integrate"),
            self.set.as_deref().map(StepLabel::display_set).as_deref(),
            None,
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn log_name(&self) -> String {
        StepLabel::name(
            &tr_en("Integrate"),
            self.set.as_deref(),
            None,
            self.variant.as_ref().map(|variant| variant.title.as_str()),
        )
    }

    fn run(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<IntegrationResult, StackingError> {
        let cancellation = &context.cancellation;
        let (mut usable, mut reference) = self.usable_frames(frames, context)?;
        let first_usable = usable[0].clone();

        // Pass 1: one frame at a time, statistics only. A frame that fails here is dropped before any block is built.
        let mut adjustments: Vec<Vec<Adjustment>> = Vec::new();
        if self.normalizes {
            let (kept, kept_adjustments) = Self::normalization_pass(&usable, context)?;
            usable = kept;
            adjustments = kept_adjustments;
        }
        if usable.is_empty() {
            return Err(StackingError::NoFrames);
        }
        // The reference metadata comes from the first frame that is actually integrated.
        if usable[0] != first_usable {
            reference = FitsReader.read_info(&usable[0])?;
        }

        let (width, height, channels) =
            (reference.width, reference.height, reference.channel_count);
        let bytes_per_row = usable
            .len()
            .saturating_mul(width)
            .saturating_mul(channels)
            .saturating_mul(size_of::<f32>());
        // At most `memory_budget` bytes per block, and never fewer than `minimum_blocks` blocks so the progress bar moves during
        // a long integration (a master of 20 frames would otherwise be one or two blocks and look frozen).
        let block_rows = height
            .min((self.memory_budget / bytes_per_row).max(1))
            .min(height.div_ceil(self.minimum_blocks.max(1)).max(1));
        let block_count = height.div_ceil(block_rows);

        let plane_count = width * height * channels;
        let mut pixels = vec![0.0_f32; plane_count];
        let mut rejection_pixels = if self.makes_rejection_map {
            vec![0.0_f32; plane_count]
        } else {
            Vec::new()
        };
        let mut coverage_pixels = if self.makes_coverage {
            vec![0.0_f32; width * height]
        } else {
            Vec::new()
        };
        let mut rejections: Vec<FrameRejection> = usable
            .iter()
            .map(|frame| FrameRejection::new(frame, 0, 0))
            .collect();
        let name = StepName::of(self);

        context.report(name.progress(0, block_count));
        let read_limit = context.max_concurrent_frames.max(8);
        for block in 0..block_count {
            cancellation.check()?;
            let rows = (block * block_rows)..height.min((block + 1) * block_rows);
            let slices = parallel_map(usable.len(), read_limit, cancellation, |index| {
                let mut slice = FitsReader.read_rows(rows.clone(), &usable[index])?;
                if self.normalizes {
                    adjustments[index]
                        .iter()
                        .enumerate()
                        .for_each(|(channel, adjustment)| adjustment.apply(&mut slice, channel));
                }
                Ok::<ImageBuffer, ImageFileError>(slice)
            })?;
            let slices = slices
                .into_iter()
                .collect::<Result<Vec<ImageBuffer>, ImageFileError>>()?;

            let outputs = self.combine(&slices, rows.len(), width, cancellation);
            cancellation.check()?;
            for output in outputs {
                output.merge_into(
                    BlockTarget {
                        rows: rows.clone(),
                        width,
                        height,
                    },
                    &mut pixels,
                    &mut rejection_pixels,
                    &mut coverage_pixels,
                    &mut rejections,
                );
            }
            context.report(name.progress(block + 1, block_count));
        }

        context.report(StackingEvent::Rejections {
            counts: rejections.clone(),
            samples_per_frame: plane_count,
        });

        let mut metadata = reference.metadata;
        metadata
            .header_cards
            .insert("NCOMBINE".to_string(), usable.len().to_string());
        Ok(IntegrationResult {
            image: ImageBuffer::new(width, height, channels, pixels)?.with_metadata(metadata),
            rejection_map: if self.makes_rejection_map {
                Some(ImageBuffer::new(width, height, channels, rejection_pixels)?)
            } else {
                None
            },
            rejections,
            coverage: if self.makes_coverage {
                Some(ImageBuffer::new(width, height, 1, coverage_pixels)?)
            } else {
                None
            },
        })
    }
}

impl IntegrationStep {
    /// The frames the integration can use, in input order, and the header of the first one. The headers and data sections of all
    /// frames are checked on several threads (it is only file access); the verdicts are then taken in input order, so the first
    /// readable frame is the reference and the skips come in order.
    fn usable_frames(
        &self,
        frames: &[PathBuf],
        context: &StackingContext,
    ) -> Result<(Vec<PathBuf>, FitsImageInfo), StackingError> {
        let inspected = parallel_map(
            frames.len(),
            context.max_concurrent_frames.max(8),
            &context.cancellation,
            |index| {
                let info = FitsReader.read_info(&frames[index])?;
                // Without normalization no pass reads whole frames, so a cut-off one would only fail in the blocks.
                FitsReader.validate_data_section(&frames[index])?;
                Ok::<FitsImageInfo, ImageFileError>(info)
            },
        )?;
        let mut usable: Vec<PathBuf> = Vec::new();
        let mut reference: Option<FitsImageInfo> = None;
        for (frame, verdict) in frames.iter().zip(inspected) {
            match verdict {
                Ok(info) => match &reference {
                    None => {
                        reference = Some(info);
                        usable.push(frame.clone());
                    }
                    Some(first)
                        if info.width == first.width
                            && info.height == first.height
                            && info.channel_count == first.channel_count =>
                    {
                        usable.push(frame.clone());
                    }
                    Some(first) => context.report(StackingEvent::Skipped {
                        frame: frame.clone(),
                        reason: tr_log("Size or channel count differs from the first frame (expected %lld×%lld, %lld channels)", &[&first.width, &first.height, &first.channel_count]),
                    }),
                },
                Err(error) => context.report(StackingEvent::Skipped {
                    frame: frame.clone(),
                    reason: LogText::from_error(&error),
                }),
            }
        }
        let reference = reference.ok_or(StackingError::NoFrames)?;
        Ok((usable, reference))
    }

    /// Pass 1: median and MAD of every frame, matched to the first kept frame. The frames are measured on several threads, at
    /// most `max_concurrent_frames` of them in memory at once; the results are then taken in input order, so the first kept frame
    /// stays the reference and the skips are reported in order. Reports the [`StackingEvent::Normalization`] of the kept frames.
    fn normalization_pass(
        usable: &[PathBuf],
        context: &StackingContext,
    ) -> Result<(Vec<PathBuf>, Vec<Vec<Adjustment>>), StackingError> {
        let measured = parallel_map(
            usable.len(),
            context.max_concurrent_frames,
            &context.cancellation,
            |index| {
                Ok::<Vec<ChannelStatistics>, ImageFileError>(
                    FitsReader.read(&usable[index])?.channel_statistics(),
                )
            },
        )?;
        let mut kept: Vec<PathBuf> = Vec::new();
        let mut adjustments: Vec<Vec<Adjustment>> = Vec::new();
        let mut reference_statistics: Vec<ChannelStatistics> = Vec::new();
        for (frame, result) in usable.iter().zip(measured) {
            let statistics = match result {
                Ok(statistics) => statistics,
                Err(error) => {
                    context.report(StackingEvent::Skipped {
                        frame: frame.clone(),
                        reason: LogText::from_error(&error),
                    });
                    continue;
                }
            };
            if kept.is_empty() {
                reference_statistics = statistics.clone();
            }
            adjustments.push(
                statistics
                    .iter()
                    .zip(&reference_statistics)
                    .map(|(frame, reference)| Adjustment::new(*frame, *reference))
                    .collect(),
            );
            kept.push(frame.clone());
        }
        if !kept.is_empty() {
            context.report(StackingEvent::Normalization(
                kept.iter()
                    .zip(&adjustments)
                    .map(|(frame, channels)| {
                        let count = channels.len() as f64;
                        let scale: f64 = channels
                            .iter()
                            .fold(0.0, |sum, channel| sum + f64::from(channel.scale));
                        let offset: f64 = channels.iter().fold(0.0, |sum, channel| {
                            sum + f64::from(
                                channel.reference_median - channel.median * channel.scale,
                            )
                        });
                        FrameNormalization {
                            frame: frame.clone(),
                            scale: scale / count,
                            offset: offset / count,
                        }
                    })
                    .collect(),
            ));
        }
        Ok((kept, adjustments))
    }

    /// Combines the rows of one block. Rows are independent: every chunk combines its own rows with its own scratch and rejection
    /// counts and returns what it made, which the caller merges.
    fn combine(
        &self,
        slices: &[ImageBuffer],
        row_count: usize,
        width: usize,
        cancellation: &CancellationFlag,
    ) -> Vec<ChunkOutput> {
        let frame_count = slices.len() as f32;
        let planes: Vec<&[f32]> = slices.iter().map(ImageBuffer::pixels).collect();
        let channels = slices[0].channel_count();
        let network = SortingNetwork::new(planes.len());
        parallel::map_ranges(channels * row_count, |lines| {
            // `LANES` pixels at a time: their values per frame are sorted together, then each pixel is clipped on its own.
            let mut rows = vec![[0.0_f32; LANES]; planes.len()];
            let mut sorted = vec![0.0_f32; planes.len()];
            let mut output = ChunkOutput::new(lines.clone(), width, planes.len(), self, row_count);
            for line in lines {
                if cancellation.is_cancelled() {
                    break;
                }
                let (channel, row) = (line / row_count, line % row_count);
                let start = channel * width * row_count + row * width;
                for first in (0..width).step_by(LANES) {
                    let lanes = LANES.min(width - first);
                    let mut gaps = [0_usize; LANES];
                    for (values, plane) in rows.iter_mut().zip(&planes) {
                        let source = &plane[start + first..start + first + lanes];
                        for (lane, &value) in source.iter().enumerate() {
                            // NaN means no data; it sorts behind everything as +infinity and is cut off by the count.
                            let gap = value.is_nan();
                            gaps[lane] += usize::from(gap);
                            values[lane] = if gap { f32::INFINITY } else { value };
                        }
                    }
                    network.sort_lanes(&mut rows);
                    for (lane, &gap_count) in gaps.iter().enumerate().take(lanes) {
                        let valid = planes.len() - gap_count;
                        for (slot, values) in sorted[..valid].iter_mut().zip(&rows) {
                            *slot = values[lane];
                        }
                        let offset = start + first + lane;
                        // The no-data mask is the same in every channel after alignment, so channel 0 counts for all.
                        if self.makes_coverage && channel == 0 {
                            output.coverage.push(valid as f32 / frame_count);
                        }
                        let clipped = self.clipping.clip_sorted(&sorted[..valid]);
                        output.image.push(match clipped.kept {
                            None => self.empty_value,
                            Some(_) => clipped.mean,
                        });
                        if self.makes_rejection_map {
                            output.rejection.push(clipped.rejected as f32 / frame_count);
                        }
                        // Rare, so the values are only looked at again when something was rejected: the frame blocks
                        // still hold each value under its frame.
                        if clipped.rejected > 0
                            && let Some(kept) = clipped.kept
                        {
                            for (index, plane) in planes.iter().enumerate() {
                                let value = plane[offset];
                                if value < *kept.start() {
                                    output.low[index] += 1;
                                } else if value > *kept.end() {
                                    output.high[index] += 1;
                                }
                            }
                        }
                    }
                }
            }
            output
        })
    }
}

/// What one chunk of lines (a line is one row of one channel) of a block produced.
struct ChunkOutput {
    lines: Range<usize>,
    /// `width` values per line.
    image: Vec<f32>,
    /// `width` values per line, empty without a rejection map.
    rejection: Vec<f32>,
    /// `width` values per line of channel 0, empty without coverage.
    coverage: Vec<f32>,
    low: Vec<usize>,
    high: Vec<usize>,
}

/// Where a block sits in the image.
struct BlockTarget {
    rows: Range<usize>,
    width: usize,
    height: usize,
}

impl ChunkOutput {
    fn new(
        lines: Range<usize>,
        width: usize,
        frame_count: usize,
        step: &IntegrationStep,
        row_count: usize,
    ) -> ChunkOutput {
        let values = lines.len() * width;
        let first_channel_lines = lines.end.min(row_count).saturating_sub(lines.start);
        ChunkOutput {
            image: Vec::with_capacity(values),
            rejection: Vec::with_capacity(if step.makes_rejection_map { values } else { 0 }),
            coverage: Vec::with_capacity(if step.makes_coverage {
                first_channel_lines * width
            } else {
                0
            }),
            low: vec![0; frame_count],
            high: vec![0; frame_count],
            lines,
        }
    }

    /// Writes the chunk into the output planes and adds its rejection counts to the totals.
    fn merge_into(
        self,
        target: BlockTarget,
        pixels: &mut [f32],
        rejection_pixels: &mut [f32],
        coverage_pixels: &mut [f32],
        rejections: &mut [FrameRejection],
    ) {
        let BlockTarget {
            rows,
            width,
            height,
        } = target;
        let row_count = rows.len();
        for (position, line) in self.lines.clone().enumerate() {
            let (channel, row) = (line / row_count, line % row_count);
            let destination = channel * width * height + (rows.start + row) * width;
            let source = position * width..(position + 1) * width;
            pixels[destination..destination + width].copy_from_slice(&self.image[source.clone()]);
            if !self.rejection.is_empty() {
                rejection_pixels[destination..destination + width]
                    .copy_from_slice(&self.rejection[source]);
            }
            // Coverage values exist for the lines of channel 0 only, which come first in the chunk.
            if !self.coverage.is_empty() && channel == 0 {
                let destination = (rows.start + row) * width;
                coverage_pixels[destination..destination + width]
                    .copy_from_slice(&self.coverage[position * width..(position + 1) * width]);
            }
        }
        for (rejection, (low, high)) in rejections.iter_mut().zip(self.low.iter().zip(&self.high)) {
            rejection.low += low;
            rejection.high += high;
        }
    }
}

/// `v' = (v - median) * scale + reference_median` for one channel of one frame.
#[derive(Debug, Clone, Copy)]
struct Adjustment {
    median: f32,
    scale: f32,
    reference_median: f32,
}

impl Adjustment {
    fn new(frame: ChannelStatistics, reference: ChannelStatistics) -> Adjustment {
        Adjustment {
            median: frame.median,
            reference_median: reference.median,
            // A flat channel has no spread to match; leave its scale alone instead of dividing by zero.
            scale: if frame.mad == 0.0 || reference.mad == 0.0 {
                1.0
            } else {
                reference.mad / frame.mad
            },
        }
    }

    fn apply(&self, image: &mut ImageBuffer, channel: usize) {
        let range = image.channel_range(channel);
        for value in &mut image.pixels_mut()[range] {
            *value = (*value - self.median) * self.scale + self.reference_median;
        }
    }
}

/// `body` for every index on up to `limit` threads; the results in index order. A cancelled run ends with
/// [`StackingError::Cancelled`] as soon as the items in flight are done (Swift: `parallelMap`).
fn parallel_map<T: Send>(
    count: usize,
    limit: usize,
    cancellation: &CancellationFlag,
    body: impl Fn(usize) -> T + Sync,
) -> Result<Vec<T>, StackingError> {
    let next = AtomicUsize::new(0);
    let slots: Vec<Mutex<Option<T>>> = (0..count).map(|_| Mutex::new(None)).collect();
    std::thread::scope(|scope| {
        for _ in 0..limit.min(count).max(1) {
            scope.spawn(|| {
                while !cancellation.is_cancelled() {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    if index >= count {
                        return;
                    }
                    let value = body(index);
                    if let Ok(mut slot) = slots[index].lock() {
                        *slot = Some(value);
                    }
                }
            });
        }
    });
    cancellation.check()?;
    slots
        .into_iter()
        .map(|slot| slot.into_inner().ok().flatten())
        .collect::<Option<Vec<T>>>()
        .ok_or_else(|| StackingError::Other("A frame worker panicked.".to_string()))
}

fn physical_memory_bytes() -> u64 {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            && let Ok(text) = String::from_utf8(output.stdout)
            && let Ok(bytes) = text.trim().parse::<u64>()
        {
            return bytes;
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/meminfo") {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:")
                    && let Some(kilobytes) = rest.split_whitespace().next()
                    && let Ok(kilobytes) = kilobytes.parse::<u64>()
                {
                    return kilobytes * 1024;
                }
            }
        }
    }
    // Unknown: assume a machine that holds a few frames.
    8_000_000_000
}
