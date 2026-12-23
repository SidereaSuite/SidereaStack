//! Swift: `StackingLog`. The technical log of one stacking run, in plain text like PixInsight's WBPP log: the run settings and frame
//! groups, then every step with its start time, frame count, cache use and duration, the frames that were skipped, the notes the
//! pipeline reported, the reference and the per-frame star counts, matches and transforms of an alignment, the trails found and
//! blanked in each frame (and the lines the trail removal left alone), the per-frame normalization and rejection counts of an
//! integration and finally how the run ended. A log that has not been concluded says so at the top: it is the state of a run in
//! progress (`StackingLogWriter` writes it while the run goes on).
//!
//! It is fed with the [`StackingEvent`]s of the run ([`StackingLog::record`]) and renders the text on demand
//! ([`StackingLog::render`]). Events can arrive from any thread. The clock is injectable so tests get fixed times. The text is
//! English — it is a log meant to be pasted into a bug report or compared with other tools, not UI.
//!
//! Not ported: `Outcome.stacked(results)` and `Outcome.mastersBuilt(masters)`, which need `StackedResult` and `BuiltMaster` of the
//! pipeline; the pipeline module builds the `Outcome::Finished` lines itself (the formats are in the Swift doc comments:
//! "Stack of 12 frames, 4×2, RGB, filter CL" and "Dark 180 s: 20 frames, saved to master-dark.fits, added to the library").

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use unicode_segmentation::UnicodeSegmentation;

use crate::alignment_report::{
    AlignmentResults, AlignmentStatus, FrameAlignment, FrameNormalization,
};
use crate::log_text::LogText;
use crate::stacking_log_header::StackingLogHeader;
use crate::step::{FrameRejection, StackingEvent};
use crate::time::{CaptureTime, Moment, Zone};

/// The clock of a log: Unix seconds with a fraction (UTC), so a step's duration keeps its tenths. Tests give it fixed times.
pub type LogClock = Box<dyn Fn() -> f64 + Send + Sync>;

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// The run produced its result; the lines describe it (a stack, or the masters that were built).
    Finished(Vec<String>),
    /// The message in English: the log is English, whatever language the error came in.
    Failed(LogText),
    Cancelled,
}

#[derive(Debug, Clone)]
struct Note {
    time: f64,
    text: String,
}

/// What happened outside any step, or inside one; the lines keep their order within a block.
#[derive(Debug, Clone)]
enum Line {
    Skipped { frame: String, reason: String },
    Note(Note),
}

#[derive(Debug, Clone)]
struct Rejections {
    counts: Vec<FrameRejection>,
    samples_per_frame: usize,
}

#[derive(Debug, Clone)]
struct TrailsMasked {
    frame: PathBuf,
    count: usize,
    pixels: usize,
}

#[derive(Debug, Clone)]
struct Step {
    name: String,
    frame_count: usize,
    started: f64,
    finished: Option<f64>,
    reused: bool,
    lines: Vec<Line>,
    rejections: Option<Rejections>,
    alignment: AlignmentResults,
    normalization: Option<Vec<FrameNormalization>>,
    trails: Vec<TrailsMasked>,
}

#[derive(Debug, Clone)]
enum Block {
    Step(Box<Step>),
    /// Lines reported between steps (premade masters, the master library, ...).
    Notes(Vec<Line>),
}

#[derive(Debug, Clone)]
struct State {
    started: f64,
    header: Option<StackingLogHeader>,
    blocks: Vec<Block>,
    /// Index into `blocks` of the step that has started and not finished.
    open_step: Option<usize>,
    ended: Option<f64>,
    outcome: Option<Outcome>,
    saved_results: Vec<PathBuf>,
}

impl State {
    /// The step that has started and not finished.
    fn open_step_mut(&mut self) -> Option<&mut Step> {
        let index = self.open_step?;
        match self.blocks.get_mut(index) {
            Some(Block::Step(step)) => Some(step),
            _ => None,
        }
    }

    /// Adds a line to the open step, or to the notes block at the end.
    fn append(&mut self, line: Line) {
        if let Some(step) = self.open_step_mut() {
            step.lines.push(line);
        } else if let Some(Block::Notes(lines)) = self.blocks.last_mut() {
            lines.push(line);
        } else {
            self.blocks.push(Block::Notes(vec![line]));
        }
    }
}

pub struct StackingLog {
    clock: LogClock,
    zone: Zone,
    state: Mutex<State>,
}

impl StackingLog {
    /// A log on the given clock; its own times are written in `zone`.
    pub fn new(clock: LogClock, zone: Zone) -> StackingLog {
        let started = clock();
        StackingLog {
            clock,
            zone,
            state: Mutex::new(State {
                started,
                header: None,
                blocks: Vec::new(),
                open_step: None,
                ended: None,
                outcome: None,
                saved_results: Vec::new(),
            }),
        }
    }

    /// A log on the system clock (Swift's default arguments).
    pub fn with_system_clock(zone: Zone) -> StackingLog {
        StackingLog::new(Box::new(Self::system_seconds), zone)
    }

    /// The system clock as a [`LogClock`] reads it: Unix seconds with a fraction.
    pub fn system_seconds() -> f64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |elapsed| elapsed.as_secs_f64())
    }

    /// The whole second of a clock reading, as a [`Moment`] (for file names).
    pub fn moment_of(seconds: f64) -> Moment {
        seconds.floor() as Moment
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        // A panic while the lock is held leaves the state as it was; a log is still better than none.
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // MARK: Recording

    /// Sets the settings and frame groups the log opens with. A run that fails before this point has no such part.
    pub fn begin(&self, header: StackingLogHeader) {
        self.lock().header = Some(header);
    }

    /// Adds what the run reported. Progress is not logged.
    pub fn record(&self, event: &StackingEvent) {
        let now = (self.clock)();
        let mut state = self.lock();
        match event {
            StackingEvent::Progress { .. } => {}
            StackingEvent::StepStarted { step, frame_count } => {
                // One that never finished stays unfinished and renders as interrupted.
                state.open_step = None;
                state.blocks.push(Block::Step(Box::new(Step {
                    name: step.clone(),
                    frame_count: *frame_count,
                    started: now,
                    finished: None,
                    reused: false,
                    lines: Vec::new(),
                    rejections: None,
                    alignment: AlignmentResults::new(),
                    normalization: None,
                    trails: Vec::new(),
                })));
                state.open_step = Some(state.blocks.len() - 1);
            }
            StackingEvent::StepFinished { step, reused } => {
                let Some(index) = state.open_step else { return };
                let Some(Block::Step(open)) = state.blocks.get_mut(index) else {
                    return;
                };
                if open.name != *step {
                    return;
                }
                open.finished = Some(now);
                open.reused = *reused;
                state.open_step = None;
            }
            StackingEvent::Skipped { frame, reason } => state.append(Line::Skipped {
                frame: last_component(frame),
                reason: reason.english().to_string(),
            }),
            StackingEvent::Message(text) => state.append(Line::Note(Note {
                time: now,
                text: text.english().to_string(),
            })),
            StackingEvent::Rejections {
                counts,
                samples_per_frame,
            } => {
                if let Some(open) = state.open_step_mut() {
                    open.rejections = Some(Rejections {
                        counts: counts.clone(),
                        samples_per_frame: *samples_per_frame,
                    });
                }
            }
            StackingEvent::StarsDetected { .. }
            | StackingEvent::ReferenceChosen { .. }
            | StackingEvent::Aligned(_) => {
                if let Some(open) = state.open_step_mut() {
                    open.alignment.record(event);
                }
            }
            StackingEvent::Normalization(list) => {
                if let Some(open) = state.open_step_mut() {
                    open.normalization = Some(list.clone());
                }
            }
            StackingEvent::TrailsMasked {
                frame,
                count,
                pixels,
                left_alone,
            } => {
                if let Some(open) = state.open_step_mut() {
                    open.trails.push(TrailsMasked {
                        frame: frame.clone(),
                        count: *count,
                        pixels: *pixels,
                    });
                    if *left_alone > 0 {
                        open.lines.push(Line::Note(Note {
                            time: now,
                            text: format!(
                                "{}: left alone {left_alone} straight {} that other frames have at the same place (a diffraction spike, a hot column)",
                                last_component(frame),
                                if *left_alone == 1 { "line" } else { "lines" }
                            ),
                        }));
                    }
                }
            }
        }
    }

    /// Ends the log: the run is over, one way or another. A step that was still running is marked as interrupted.
    pub fn conclude(&self, outcome: Outcome) {
        let now = (self.clock)();
        let mut state = self.lock();
        state.ended = Some(now);
        state.outcome = Some(outcome);
    }

    /// The files the finished stacks were saved to, which the log names in its result.
    pub fn set_saved_results(&self, files: Vec<PathBuf>) {
        self.lock().saved_results = files;
    }

    // MARK: Rendering

    pub fn render(&self) -> String {
        let snapshot = self.lock().clone();
        let now = (self.clock)();
        let times = Formatters { zone: &self.zone };
        let mut out: Vec<String> = Vec::new();

        out.push(heading("SIDEREA STACKING LOG"));
        let mut title: Vec<(String, String)> = Vec::new();
        if let Some(version) = snapshot
            .header
            .as_ref()
            .and_then(|h| h.app_version.as_ref())
        {
            title.push(("Siderea Stack".into(), version.clone()));
        }
        if let Some(name) = snapshot
            .header
            .as_ref()
            .and_then(|h| h.project_name.as_ref())
        {
            title.push(("Project".into(), name.clone()));
        }
        if let Some(header) = &snapshot.header {
            title.push(("Run".into(), header.run_type.clone()));
        }
        title.push(("Started".into(), times.date_time(snapshot.started)));
        if snapshot.outcome.is_none() {
            title.push((
                "Status".into(),
                format!("Run in progress — last update {}", times.time(now)),
            ));
        }
        out.extend(aligned(&title));

        if let Some(header) = &snapshot.header {
            out.push(String::new());
            out.push(heading("SETTINGS"));
            let settings: Vec<(String, String)> = header
                .settings
                .iter()
                .map(|entry| (entry.label.clone(), entry.value.clone()))
                .collect();
            out.extend(aligned(&settings));
            for group in &header.groups {
                out.push(String::new());
                out.push(heading(&group.title));
                let entries: Vec<(String, String)> = group
                    .entries
                    .iter()
                    .map(|entry| (entry.label.clone(), entry.value.clone()))
                    .collect();
                out.extend(aligned(&entries));
            }
        }

        for block in &snapshot.blocks {
            match block {
                Block::Notes(lines) => {
                    out.push(String::new());
                    out.push(heading("NOTES"));
                    out.extend(aligned(&entries_of(lines, &times)));
                }
                Block::Step(step) => {
                    out.push(String::new());
                    out.push(heading(&step.name));
                    out.extend(render_step(
                        step,
                        snapshot.ended.unwrap_or(now),
                        snapshot.ended.is_none(),
                        &times,
                    ));
                }
            }
        }

        out.push(String::new());
        out.push(heading("RESULT"));
        let mut result: Vec<(String, String)> = Vec::new();
        match &snapshot.outcome {
            None => result.push(("Status".into(), "Running".into())),
            Some(Outcome::Finished(lines)) => {
                result.push(("Status".into(), "Finished".into()));
                result.extend(
                    lines
                        .iter()
                        .map(|line| ("Result".to_string(), line.clone())),
                );
            }
            Some(Outcome::Failed(message)) => {
                result.push(("Status".into(), "Failed".into()));
                result.push(("Error".into(), message.english().to_string()));
            }
            Some(Outcome::Cancelled) => result.push(("Status".into(), "Cancelled".into())),
        }
        let end = snapshot.ended.unwrap_or(now);
        let at = 1.min(result.len());
        result.insert(at, ("Ended".into(), times.time(end)));
        let at = 2.min(result.len());
        result.insert(at, ("Duration".into(), duration(end - snapshot.started)));
        for saved in &snapshot.saved_results {
            result.push(("Saved as".into(), saved.to_string_lossy().into_owned()));
        }
        out.extend(aligned(&result));
        out.join("\n") + "\n"
    }
}

fn render_step(step: &Step, end_of_run: f64, is_running: bool, times: &Formatters) -> Vec<String> {
    let mut properties: Vec<(String, String)> = vec![
        ("Started".into(), times.time(step.started)),
        ("Frames".into(), step.frame_count.to_string()),
        (
            "Cache".into(),
            match step.finished {
                None => "-".into(),
                Some(_) if step.reused => "reused".into(),
                Some(_) => "computed".into(),
            },
        ),
    ];
    if let Some(finished) = step.finished {
        properties.push(("Duration".into(), duration(finished - step.started)));
    } else {
        properties.push((
            "Duration".into(),
            duration(end_of_run - step.started)
                + if is_running {
                    " (running)"
                } else {
                    " (interrupted)"
                },
        ));
    }
    if let Some(reference) = step.alignment.reference() {
        properties.push((
            "Reference".into(),
            format!(
                "{} ({} stars, FWHM (alignment stars) {:.2} px)",
                last_component(&reference.frame),
                reference.stars,
                reference.fwhm
            ),
        ));
    }
    properties.extend(entries_of(&step.lines, times));
    let mut out = aligned(&properties);
    if !step.alignment.frames().is_empty() {
        out.extend(alignment_table(step.alignment.frames()));
    }
    if let Some(normalization) = &step.normalization {
        out.extend(normalization_table(normalization));
    }
    if !step.trails.is_empty() {
        out.extend(trails_table(&step.trails));
    }
    if let Some(rejections) = &step.rejections {
        out.extend(rejection_table(rejections));
    }
    out
}

fn entries_of(lines: &[Line], times: &Formatters) -> Vec<(String, String)> {
    lines
        .iter()
        .map(|line| match line {
            Line::Skipped { frame, reason } => {
                ("Skipped".to_string(), format!("{frame} - {reason}"))
            }
            Line::Note(note) => (
                "Note".to_string(),
                format!("[{}] {}", times.time(note.time), note.text),
            ),
        })
        .collect()
}

/// WBPP's "Pixel rejection counts": per frame the values rejected below and above the clipping window, absolute and as a share of
/// the frame's samples, and the sum over all frames.
fn rejection_table(rejections: &Rejections) -> Vec<String> {
    let samples = rejections.samples_per_frame.max(1);
    fn percent(count: usize, total: usize) -> String {
        format!("{:.3}%", count as f64 / total.max(1) as f64 * 100.0)
    }
    let mut rows: Vec<Vec<String>> = vec![
        ["Frame", "Low", "High", "Low %", "High %"]
            .map(String::from)
            .to_vec(),
    ];
    for count in &rejections.counts {
        rows.push(vec![
            last_component(&count.frame),
            count.low.to_string(),
            count.high.to_string(),
            percent(count.low, samples),
            percent(count.high, samples),
        ]);
    }
    let low: usize = rejections.counts.iter().map(|count| count.low).sum();
    let high: usize = rejections.counts.iter().map(|count| count.high).sum();
    let all = samples * rejections.counts.len();
    rows.push(vec![
        "Total".into(),
        low.to_string(),
        high.to_string(),
        percent(low, all),
        percent(high, all),
    ]);
    let mut out = vec![
        String::new(),
        format!(
            "Pixel rejection counts ({} samples per frame)",
            rejections.samples_per_frame
        ),
    ];
    out.extend(layout(&rows, &[0]));
    out
}

/// The star alignment of a step: per frame the stars the detector found, how many of them matched the reference's, the displacement
/// of the frame's center, the rotation, the scale and the outcome. "-" where there is nothing to say.
fn alignment_table(alignments: &[FrameAlignment]) -> Vec<String> {
    let mut rows: Vec<Vec<String>> = vec![
        [
            "Frame", "Stars", "Matched", "dX", "dY", "Rotation", "Scale", "Status",
        ]
        .map(String::from)
        .to_vec(),
    ];
    for alignment in alignments {
        let geometry = alignment.geometry;
        let dash = || "-".to_string();
        rows.push(vec![
            last_component(&alignment.frame),
            alignment.stars.to_string(),
            alignment.matched.map_or_else(dash, |m| m.to_string()),
            geometry.map_or_else(dash, |g| format!("{:+.2}", g.shift_x)),
            geometry.map_or_else(dash, |g| format!("{:+.2}", g.shift_y)),
            geometry.map_or_else(dash, |g| format!("{:+.3}°", g.rotation)),
            geometry.map_or_else(dash, |g| format!("{:.5}", g.scale)),
            alignment_status(alignment).to_string(),
        ]);
    }
    let mut out = vec![String::new(), "Star alignment".to_string()];
    out.extend(layout(&rows, &[0, 7]));
    out
}

fn alignment_status(alignment: &FrameAlignment) -> &'static str {
    match alignment.status {
        AlignmentStatus::Detected => "stars counted",
        AlignmentStatus::Reference => "reference",
        AlignmentStatus::Aligned => "aligned",
        AlignmentStatus::NotMatched => "not matched",
    }
}

/// The trail removal: per frame how many satellite or aircraft trails were found and blanked, and how many pixel positions that took
/// (a frame without a trail is listed with zeros, so the table shows that the step looked at it).
fn trails_table(trails: &[TrailsMasked]) -> Vec<String> {
    let mut rows: Vec<Vec<String>> = vec![
        ["Frame", "Trails", "Pixels masked"]
            .map(String::from)
            .to_vec(),
    ];
    for entry in trails {
        rows.push(vec![
            last_component(&entry.frame),
            entry.count.to_string(),
            entry.pixels.to_string(),
        ]);
    }
    rows.push(vec![
        "Total".into(),
        trails
            .iter()
            .map(|entry| entry.count)
            .sum::<usize>()
            .to_string(),
        trails
            .iter()
            .map(|entry| entry.pixels)
            .sum::<usize>()
            .to_string(),
    ]);
    let mut out = vec![
        String::new(),
        "Trail removal (straight, long, thin streaks set to NaN before the integration)"
            .to_string(),
    ];
    out.extend(layout(&rows, &[0]));
    out
}

/// The integration's normalization: `v' = v * scale + offset` per frame, averaged over the channels.
fn normalization_table(normalization: &[FrameNormalization]) -> Vec<String> {
    let mut rows: Vec<Vec<String>> = vec![["Frame", "Scale", "Offset"].map(String::from).to_vec()];
    for entry in normalization {
        rows.push(vec![
            last_component(&entry.frame),
            format!("{:.4}", entry.scale),
            format!("{:+.4}", entry.offset),
        ]);
    }
    let mut out = vec![
        String::new(),
        "Normalization (scale and offset matched to the first frame)".to_string(),
    ];
    out.extend(layout(&rows, &[0]));
    out
}

/// Rows in columns of equal width, two spaces apart and indented; the columns named in `left_aligned` are padded on the right, the
/// others on the left, so numbers line up under their headings.
fn layout(rows: &[Vec<String>], left_aligned: &[usize]) -> Vec<String> {
    let columns = rows.first().map_or(0, Vec::len);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            rows.iter()
                .map(|row| width(&row[column]))
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let cells: Vec<String> = row
                .iter()
                .enumerate()
                .map(|(column, cell)| {
                    let padding = " ".repeat(widths[column] - width(cell));
                    if left_aligned.contains(&column) {
                        format!("{cell}{padding}")
                    } else {
                        format!("{padding}{cell}")
                    }
                })
                .collect();
            format!("  {}", cells.join("  ").trim_matches(is_inline_space))
        })
        .collect()
}

/// Swift's `CharacterSet.whitespaces`: spaces and tabs, no line breaks.
fn is_inline_space(character: char) -> bool {
    character.is_whitespace()
        && !matches!(
            character,
            '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
}

/// The length of a text in user-perceived characters, which is what Swift's `String.count` counts.
fn width(text: &str) -> usize {
    text.graphemes(true).count()
}

/// The last component of a path as text (Swift: `lastPathComponent`).
fn last_component(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.to_string_lossy().into_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

// MARK: Formatting

/// The times of the log: local, in the log's zone.
struct Formatters<'a> {
    zone: &'a Zone,
}

impl Formatters<'_> {
    /// "yyyy-MM-dd HH:mm:ss xxx": with the offset, so the two 02:30 of the night the clocks go back are told apart.
    fn date_time(&self, seconds: f64) -> String {
        let (date, clock, offset) = self.parts(seconds);
        format!("{date} {clock} {offset}")
    }

    /// The time of day; in the hour that repeats when the clocks go back the offset follows ("02:30:00 +02:00"), as in the
    /// "Started" line.
    fn time(&self, seconds: f64) -> String {
        let (_, clock, offset) = self.parts(seconds);
        if CaptureTime::is_ambiguous(StackingLog::moment_of(seconds), self.zone) {
            format!("{clock} {offset}")
        } else {
            clock
        }
    }

    /// The local date ("2026-10-28"), the local time ("14:03:12") and the offset to UTC ("+02:00") of a clock reading.
    fn parts(&self, seconds: f64) -> (String, String, String) {
        let moment = StackingLog::moment_of(seconds);
        let offset = self.zone.seconds_from_gmt(moment);
        let local = moment + i64::from(offset);
        let (year, month, day) = CaptureTime::civil_from_days(local.div_euclid(86_400));
        let second_of_day = local.rem_euclid(86_400);
        let sign = if offset < 0 { '-' } else { '+' };
        let magnitude = offset.abs();
        (
            format!("{year:04}-{month:02}-{day:02}"),
            format!(
                "{:02}:{:02}:{:02}",
                second_of_day / 3600,
                second_of_day % 3600 / 60,
                second_of_day % 60
            ),
            format!("{sign}{:02}:{:02}", magnitude / 3600, magnitude % 3600 / 60),
        )
    }
}

fn heading(title: &str) -> String {
    format!("******************** {title} ********************")
}

/// "Label    : value" lines with the colons in one column.
fn aligned(entries: &[(String, String)]) -> Vec<String> {
    let label_width = entries
        .iter()
        .map(|(label, _)| width(label))
        .max()
        .unwrap_or(0);
    entries
        .iter()
        .map(|(label, value)| {
            format!(
                "{label}{} : {value}",
                " ".repeat(label_width - width(label))
            )
        })
        .collect()
}

/// "12.0 s" below a minute, "2m 28s", "1h 02m 05s".
pub fn duration(seconds: f64) -> String {
    // 59.95 and above would print as "60.0 s" with one decimal, so it counts as the minute it rounds to.
    if seconds < 59.95 {
        return format!("{:.1} s", seconds.max(0.0));
    }
    let total = seconds.round() as i64;
    if total < 3600 {
        return format!("{}m {:02}s", total / 60, total % 60);
    }
    format!(
        "{}h {:02}m {:02}s",
        total / 3600,
        total % 3600 / 60,
        total % 60
    )
}
