//! The texts and the tree the Files panel shows for the frame list (Swift: `FrameListing.swift`): the frame selection, the second line
//! of a frame row, the groups with their session → size → filter → exposure tree, the context menus of the sessions and the summary
//! line under the project's name. Pure, so the Windows and Tauri front ends list the same. Texts are English only (SIDEREA-252);
//! where Swift passes a locale the tests of the Swift side pass `en_GB`, the `TextStyle::Gb` the Rust core writes.

use crate::l10n::{tr, trf};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::frame_project::{FrameEntry, FrameProject, MissingFrame};
use crate::sessions::{CaptureScope, CaptureSession, SessionChoiceMode};
use crate::stacking_session::{FrameGroup, StackingSession};
use crate::text_order::localized_standard_compare;
use crate::time::TextStyle;

// MARK: - Selection

/// The frames selected in a frame list (the Files panel), and the frame the next range selection starts from. Pure state, so every
/// front end selects the same way. The selection is not part of the project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrameSelection {
    urls: BTreeSet<PathBuf>,
    /// The frame a shift-click on another frame of its group selects the range from.
    anchor: Option<PathBuf>,
}

impl FrameSelection {
    pub fn new() -> FrameSelection {
        FrameSelection::default()
    }

    /// The selected frames.
    pub fn urls(&self) -> &BTreeSet<PathBuf> {
        &self.urls
    }

    /// A click on a frame of a group listed as `group`, in display order: it alone is selected; with `toggling` (⌘) it is added to
    /// or taken out of the selection; with `extending` (⇧) the range from the last clicked frame of the same group is selected
    /// instead. Without such an anchor (none yet, removed, or in another group) a shift-click behaves like a plain click. The
    /// anchor stays where a plain or ⌘ click put it, so the range can shrink or flip.
    pub fn select(&mut self, url: &Path, group: &[PathBuf], extending: bool, toggling: bool) {
        let index_of = |wanted: &Path| group.iter().position(|candidate| candidate == wanted);
        let range = if extending {
            self.anchor.as_deref().and_then(index_of).zip(index_of(url))
        } else {
            None
        };
        if let Some((from, to)) = range {
            self.urls = group[from.min(to)..=from.max(to)].iter().cloned().collect();
        } else if toggling {
            if !self.urls.remove(url) {
                self.urls.insert(url.to_path_buf());
            }
            self.anchor = Some(url.to_path_buf());
        } else {
            self.urls = BTreeSet::from([url.to_path_buf()]);
            self.anchor = Some(url.to_path_buf());
        }
    }

    pub fn clear(&mut self) {
        self.urls.clear();
        self.anchor = None;
    }

    /// Takes frames out of the selection, e.g. because they left the project.
    pub fn remove(&mut self, removed: &BTreeSet<PathBuf>) {
        self.urls.retain(|url| !removed.contains(url));
        if self
            .anchor
            .as_ref()
            .is_some_and(|anchor| removed.contains(anchor))
        {
            self.anchor = None;
        }
    }
}

// MARK: - Rows, tree, items

/// What the second line of a frame row says besides the numbers (Swift: the defaulted parameters of `detail`).
#[derive(Debug, Clone, Default)]
pub struct DetailOptions<'a> {
    /// The file is missing: it says so instead of the numbers.
    pub is_missing: bool,
    /// The last run left the frame out, with the reason; it names the reason instead of the numbers (the missing file wins).
    pub skip_reason: Option<&'a str>,
    pub is_excluded: bool,
    /// "21:14", the local time of DATE-OBS; leads the line and is left out without one.
    pub capture_time: Option<&'a str>,
}

/// A frame of the project as the Files panel lists it, loaded or missing (Swift: `FrameListing.Row`).
#[derive(Debug, Clone, PartialEq)]
pub struct ListingRow {
    pub url: PathBuf,
    pub exposure: Option<f64>,
    pub gain: Option<f64>,
    pub temperature: Option<f64>,
    pub is_missing: bool,
    /// Left out of the stack (`FrameProject::excluded`).
    pub is_excluded: bool,
    /// "21:14", the local time of DATE-OBS; `None` without one.
    pub capture_time: Option<String>,
    /// Its session is left out of the stack (`CaptureSession::is_excluded`), whatever the frame's own flag says.
    pub is_in_excluded_session: bool,
}

/// What a node of the tree stands for (Swift: `FrameListing.Node.Level`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeLevel {
    Session,
    Size,
    Filter,
    Exposure,
    /// Frames whose file was not found: nothing of their header is known.
    Missing,
}

impl NodeLevel {
    /// The case name Swift's `String(describing:)` gives ("session", "size", ...).
    pub fn name(self) -> &'static str {
        match self {
            NodeLevel::Session => "session",
            NodeLevel::Size => "size",
            NodeLevel::Filter => "filter",
            NodeLevel::Exposure => "exposure",
            NodeLevel::Missing => "missing",
        }
    }
}

/// One level of the tree under a group: session, then size (only where a session has several), then filter, then exposure time
/// (like PixInsight's WBPP). Swift: `FrameListing.Node`.
#[derive(Debug, Clone, PartialEq)]
pub struct ListingNode {
    /// A path made of the group and the values of the levels above, so it stays the same when frames come and go.
    pub id: String,
    pub level: NodeLevel,
    pub title: String,
    /// Frames below this node, loaded and missing.
    pub count: usize,
    pub children: Vec<ListingNode>,
    /// The frames of an exposure or missing node; the other levels have none of their own, in capture order.
    pub rows: Vec<ListingRow>,
    /// The session a session node stands for; `None` at the other levels. The id of the session is `scope.key()`.
    pub scope: Option<CaptureScope>,
    /// A session node whose session is left out of the stack.
    pub is_excluded: bool,
}

/// A node as a header row of the list (Swift: `FrameListing.Header`).
#[derive(Debug, Clone, PartialEq)]
pub struct ListingHeader {
    pub id: String,
    pub level: NodeLevel,
    pub title: String,
    pub count: usize,
    pub scope: Option<CaptureScope>,
    pub is_excluded: bool,
}

/// One line of the group as the Files panel draws it: a header of the tree or a frame, `depth` levels below the group.
#[derive(Debug, Clone, PartialEq)]
pub enum ListingItem {
    Header {
        header: ListingHeader,
        depth: usize,
        is_expanded: bool,
    },
    Row {
        row: ListingRow,
        depth: usize,
    },
}

impl ListingItem {
    /// Swift: `id`.
    pub fn id(&self) -> String {
        match self {
            ListingItem::Header { header, .. } => header.id.clone(),
            ListingItem::Row { row, .. } => row.url.to_string_lossy().into_owned(),
        }
    }
}

/// One group of the frame list with its rows (Swift: `FrameListing.Group`).
#[derive(Debug, Clone, PartialEq)]
pub struct ListingGroup {
    pub group: FrameGroup,
    /// Loaded frames in the order they were added, then the missing ones.
    pub rows: Vec<ListingRow>,
    /// The same frames as a tree: session → size (only if the session has more than one) → filter → exposure time, plus a node for
    /// the missing ones.
    pub nodes: Vec<ListingNode>,
}

impl ListingGroup {
    /// The lines to draw: every node as a header and, below the nodes that are open, their children or frames. `collapsed` holds
    /// the ids of the nodes the user closed; all others are open.
    pub fn items(&self, collapsed: &BTreeSet<String>) -> Vec<ListingItem> {
        fn add(
            node: &ListingNode,
            depth: usize,
            collapsed: &BTreeSet<String>,
            items: &mut Vec<ListingItem>,
        ) {
            let is_expanded = !collapsed.contains(&node.id);
            items.push(ListingItem::Header {
                header: ListingHeader {
                    id: node.id.clone(),
                    level: node.level,
                    title: node.title.clone(),
                    count: node.count,
                    scope: node.scope.clone(),
                    is_excluded: node.is_excluded,
                },
                depth,
                is_expanded,
            });
            if !is_expanded {
                return;
            }
            for child in &node.children {
                add(child, depth + 1, collapsed, items);
            }
            for row in &node.rows {
                items.push(ListingItem::Row {
                    row: row.clone(),
                    depth: depth + 1,
                });
            }
        }
        let mut items = Vec::new();
        for node in &self.nodes {
            add(node, 0, collapsed, &mut items);
        }
        items
    }

    /// The frames the list shows, top to bottom: the order a shift-click selects a range in.
    pub fn visible_rows(&self, collapsed: &BTreeSet<String>) -> Vec<ListingRow> {
        self.items(collapsed)
            .into_iter()
            .filter_map(|item| match item {
                ListingItem::Row { row, .. } => Some(row),
                ListingItem::Header { .. } => None,
            })
            .collect()
    }

    /// Loaded and missing frames.
    pub fn count(&self) -> usize {
        self.rows.len()
    }

    /// Frames left out of the stack, loaded or missing: by their own flag or because their session is.
    pub fn excluded_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| row.is_excluded || row.is_in_excluded_session)
            .count()
    }

    /// Frames a stack takes: loaded, not excluded and not in an excluded session.
    pub fn stacked_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|row| !row.is_missing && !row.is_excluded && !row.is_in_excluded_session)
            .count()
    }
}

// MARK: - Session menus

/// One session of the Session submenu (Swift: `FrameListing.SessionMenu.Choice`).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionMenuChoice {
    pub scope: CaptureScope,
    pub title: String,
    /// Every selected frame is in this session (`Several`: has it in its set).
    pub is_current: bool,
    /// Some of the selected frames are in this session, others not (`Several` only).
    pub is_mixed: bool,
}

/// What the Session submenu of the context menu offers for the selected frames (SIDEREA-105). For lights it is a choice of exactly one
/// session (`Single`); for flats, darks and bias it is "Sessions", a list of checkmarks to add a session to the frames' set or take
/// it out, with All Sessions on top (`Several`).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionMenu {
    pub mode: SessionChoiceMode,
    pub sessions: Vec<SessionMenuChoice>,
    /// Every selected frame is in All Sessions.
    pub all_sessions_is_current: bool,
    /// Whether "All Sessions" can be chosen: not for lights, which are in one session.
    pub offers_all_sessions: bool,
    /// Whether any selected frame has an assignment that "Back to Automatic Session" would take back; only offered for `Single`.
    pub can_return_to_night: bool,
}

/// What the context menu of a session node offers (Swift: `FrameListing.SessionNodeMenu`).
#[derive(Debug, Clone, PartialEq)]
pub struct SessionNodeMenu {
    pub session_id: String,
    /// The title now: the name, else the date.
    pub title: String,
    /// The name the user gave, which the rename field starts with; `None` while the title is the date.
    pub name: Option<String>,
    pub can_rename: bool,
    pub is_excluded: bool,
    /// The other sessions the frames can be merged into.
    pub merge_targets: Vec<SessionMenuChoice>,
    pub can_delete: bool,
}

// MARK: - FrameListing

/// The texts the Files panel shows for the frame list (Swift: the enum `FrameListing`).
pub struct FrameListing;

/// Width, height and channel count of a frame.
type SizeKey = (usize, usize, usize);

/// A size with the id of its node and its filter nodes.
type SizeNode = (SizeKey, String, Vec<ListingNode>);

struct Member {
    entry: FrameEntry,
    row: ListingRow,
}

impl FrameListing {
    /// The second line of a frame row: "21:14 · 180 s · g120 · −10.1 °C" from the header, a dash for a value it lacks. A frame whose
    /// file is missing says so instead, and a frame the last run left out names the reason (the missing file wins, there is nothing
    /// to skip then).
    pub fn detail(
        exposure: Option<f64>,
        gain: Option<f64>,
        temperature: Option<f64>,
        options: &DetailOptions<'_>,
    ) -> String {
        if options.is_missing {
            return tr("File not found");
        }
        if let Some(reason) = options.skip_reason {
            return Self::skipped_text(reason);
        }
        let dash = "—";
        let exposure_text =
            exposure.map_or_else(|| dash.to_string(), StackingSession::exposure_text);
        let gain_text = format!(
            "g{}",
            gain.map_or_else(|| dash.to_string(), StackingSession::gain_text)
        );
        let temperature_text = temperature.map_or_else(|| dash.to_string(), Self::temperature_text);
        let mut parts: Vec<String> = Vec::new();
        if let Some(time) = options.capture_time {
            parts.push(time.to_string());
        }
        if options.is_excluded {
            parts.push(tr("Excluded"));
        }
        parts.extend([exposure_text, gain_text, temperature_text]);
        parts.join(" · ")
    }

    /// The detail line of a listed row, as the app draws it without a run's skip reason.
    pub fn detail_of_row(row: &ListingRow) -> String {
        Self::detail(
            row.exposure,
            row.gain,
            row.temperature,
            &DetailOptions {
                is_missing: row.is_missing,
                skip_reason: None,
                is_excluded: row.is_excluded,
                capture_time: row.capture_time.as_deref(),
            },
        )
    }

    /// "Skipped: <reason>", a frame the last stacking run left out.
    pub fn skipped_text(reason: &str) -> String {
        trf("Skipped: %@", &[&reason])
    }

    /// A temperature with one decimal and a real minus sign, which lines up with the digits better than a hyphen: "−10.1"
    /// (Swift: `StackingSession.temperatureNumber`).
    pub fn temperature_number(celsius: f64) -> String {
        StackingSession::format(celsius).replace('-', "−")
    }

    /// "−10.1 °C"; a real minus sign lines up with the digits better than a hyphen.
    pub fn temperature_text(celsius: f64) -> String {
        format!("{} °C", Self::temperature_number(celsius))
    }

    /// The groups the frame list shows: the four stackable ones, and Unsorted only while loaded or missing frames are in it.
    pub fn groups_of(project: &FrameProject) -> Vec<ListingGroup> {
        let shown = Self::shown_groups(project);
        let out_sessions: BTreeSet<String> = project
            .capture_sessions
            .iter()
            .filter(|session| session.is_excluded)
            .map(|session| session.id.clone())
            .collect();
        let scopes = if out_sessions.is_empty() {
            BTreeMap::new()
        } else {
            project.capture_scope_map()
        };
        let is_out = |url: &Path| {
            scopes
                .get(url)
                .is_some_and(|scope| scope.is_out(&out_sessions))
        };
        shown
            .into_iter()
            .map(|group| {
                let entries = project.entries_in(group);
                let loaded: Vec<ListingRow> = entries
                    .iter()
                    .map(|entry| ListingRow {
                        url: entry.url.clone(),
                        exposure: entry.exposure_time,
                        gain: entry.gain,
                        temperature: entry.sensor_temperature,
                        is_missing: false,
                        is_excluded: project.is_excluded(&entry.url),
                        capture_time: project.capture_text_of(
                            entry,
                            &project.scope_of(entry),
                            TextStyle::current(),
                        ),
                        is_in_excluded_session: is_out(&entry.url),
                    })
                    .collect();
                let gone: Vec<ListingRow> = project
                    .missing_in(group)
                    .into_iter()
                    .map(|frame: &MissingFrame| ListingRow {
                        url: frame.url.clone(),
                        exposure: None,
                        gain: None,
                        temperature: None,
                        is_missing: true,
                        is_excluded: project.is_excluded(&frame.url),
                        capture_time: None,
                        is_in_excluded_session: is_out(&frame.url),
                    })
                    .collect();
                let nodes = Self::nodes(
                    group,
                    project,
                    &entries,
                    &loaded,
                    &gone,
                    group == FrameGroup::Lights,
                );
                let mut rows = loaded;
                rows.extend(gone);
                ListingGroup { group, rows, nodes }
            })
            .collect()
    }

    /// The groups of the Files panel and the sidebar: the stackable ones, Unsorted only while it holds frames, loaded or missing.
    pub(crate) fn shown_groups(project: &FrameProject) -> Vec<FrameGroup> {
        let mut shown = FrameGroup::STACKABLE.to_vec();
        if !project.session[FrameGroup::Unsorted].is_empty()
            || !project.missing_in(FrameGroup::Unsorted).is_empty()
        {
            shown.push(FrameGroup::Unsorted);
        }
        shown
    }

    /// The Session submenu for the frames at `urls`: every session of the project with a check on the ones all of the frames are
    /// in, "All Sessions" likewise (for flats, darks and bias), and whether any of them has an assignment that "Back to Automatic
    /// Session" would take back (lights).
    pub fn session_menu(urls: &BTreeSet<PathBuf>, project: &FrameProject) -> SessionMenu {
        let scopes = project.capture_scope_map();
        let selected: Vec<&CaptureScope> = urls.iter().filter_map(|url| scopes.get(url)).collect();
        let mode = project.choice_mode(urls);
        let choice = |session: &CaptureSession| {
            let scope = CaptureScope::session(session.id.clone());
            let count = selected
                .iter()
                .filter(|candidate| candidate.contains(&session.id))
                .count();
            let is_current = if mode == SessionChoiceMode::Several {
                !selected.is_empty() && count == selected.len()
            } else {
                !selected.is_empty() && selected.iter().all(|candidate| **candidate == scope)
            };
            SessionMenuChoice {
                title: session.title(),
                is_current,
                is_mixed: mode == SessionChoiceMode::Several && count > 0 && count < selected.len(),
                scope,
            }
        };
        SessionMenu {
            mode,
            sessions: project.session_list().iter().map(choice).collect(),
            all_sessions_is_current: !selected.is_empty()
                && selected.iter().all(|scope| scope.is_all()),
            offers_all_sessions: mode == SessionChoiceMode::Several,
            can_return_to_night: mode == SessionChoiceMode::Single
                && urls
                    .iter()
                    .any(|url| project.capture_scopes.contains_key(url)),
        }
    }

    /// The context menu of a session node: what can be done with the session, and the other sessions its frames can be merged into.
    /// `None` for All Sessions, which none of it makes sense for.
    pub fn session_node_menu(
        scope: &CaptureScope,
        project: &FrameProject,
    ) -> Option<SessionNodeMenu> {
        let id = scope.single_session()?.to_string();
        Some(SessionNodeMenu {
            title: project.title_of(scope),
            name: project.session_name(&id),
            can_rename: project.can_rename_session(&id),
            is_excluded: project.is_session_excluded(&id),
            merge_targets: project
                .session_list()
                .iter()
                .filter(|session| session.id != id)
                .map(|session| SessionMenuChoice {
                    scope: CaptureScope::session(session.id.clone()),
                    title: session.title(),
                    is_current: false,
                    is_mixed: false,
                })
                .collect(),
            can_delete: project.can_delete_session(&id),
            session_id: id,
        })
    }

    // MARK: Tree

    /// Session → size → filter → exposure time. Sessions come as `FrameProject::sort_key_of` orders them: All Sessions first (that
    /// is where darks and bias live), then the nights by date, sessions made by hand, "No Date" last. The size level is only there
    /// in a session with more than one size, the larger first. Filters follow by name with "No filter" last, exposure times
    /// ascending with "No exposure" last. Flats of a filter share one exposure node, because their times only vary with the light
    /// source; every other group splits by exact exposure time. Frames of a leaf are in capture order (DATE-OBS, then file name,
    /// frames without a date last). Ids are paths of the values above a node, and a filter's id holds its size even where that
    /// level is not shown, so nothing changes when a second size arrives.
    fn nodes(
        group: FrameGroup,
        project: &FrameProject,
        entries: &[FrameEntry],
        rows: &[ListingRow],
        missing: &[ListingRow],
        shows_empty_sessions: bool,
    ) -> Vec<ListingNode> {
        let prefix = group.raw_value();
        // The order is by the real moment (`FrameProject::sort_moment_of`), which a camera RAW frame's DATE-OBS is not.
        let mut moments: HashMap<&Path, i64> = HashMap::new();
        for entry in entries {
            moments
                .entry(entry.url.as_path())
                .or_insert_with(|| project.sort_moment_of(entry).unwrap_or(i64::MAX));
        }
        let mut members: Vec<Member> = entries
            .iter()
            .zip(rows)
            .map(|(entry, row)| Member {
                entry: entry.clone(),
                row: row.clone(),
            })
            .collect();
        members.sort_by(|lhs, rhs| {
            let (a, b) = (
                moments[lhs.entry.url.as_path()],
                moments[rhs.entry.url.as_path()],
            );
            if a != b {
                return a.cmp(&b);
            }
            let names =
                localized_standard_compare(&file_name(&lhs.entry.url), &file_name(&rhs.entry.url));
            if names == Ordering::Equal {
                lhs.entry.url.cmp(&rhs.entry.url)
            } else {
                names
            }
        });
        let mut by_scope: HashMap<CaptureScope, Vec<Member>> = HashMap::new();
        for member in members {
            by_scope
                .entry(project.scope_of(&member.entry))
                .or_default()
                .push(member);
        }
        let mut shown: Vec<CaptureScope> = by_scope.keys().cloned().collect();
        // A session made by hand that no frame is in yet has no node anywhere, so it could not be renamed or deleted: the Lights
        // group lists it, empty.
        if shows_empty_sessions {
            let used: Vec<CaptureScope> = project.capture_scope_map().into_values().collect();
            for session in &project.capture_sessions {
                if !FrameProject::is_derived(&session.id)
                    && !used.iter().any(|scope| scope.contains(&session.id))
                {
                    let scope = CaptureScope::session(session.id.clone());
                    if !shown.contains(&scope) {
                        shown.push(scope);
                    }
                }
            }
        }
        shown.sort_by(|lhs, rhs| {
            project
                .sort_key_of(lhs)
                .cmp(&project.sort_key_of(rhs))
                .then_with(|| lhs.key().cmp(&rhs.key()))
        });
        let mut result: Vec<ListingNode> = shown
            .into_iter()
            .map(|scope| {
                let scope_id = format!("{prefix}/@{}", scope.key());
                let in_scope = by_scope.remove(&scope).unwrap_or_default();
                let is_out = scope
                    .single_session()
                    .is_some_and(|id| project.is_session_excluded(id));
                ListingNode {
                    title: project.title_of(&scope),
                    count: in_scope.len(),
                    children: Self::size_nodes(&in_scope, group == FrameGroup::Flats, &scope_id),
                    rows: Vec::new(),
                    is_excluded: is_out,
                    level: NodeLevel::Session,
                    scope: Some(scope),
                    id: scope_id,
                }
            })
            .collect();
        if !missing.is_empty() {
            result.push(ListingNode {
                id: format!("{prefix}/missing"),
                level: NodeLevel::Missing,
                title: tr("Not found"),
                count: missing.len(),
                children: Vec::new(),
                rows: missing.to_vec(),
                scope: None,
                is_excluded: false,
            });
        }
        result
    }

    /// The size nodes of one session, or its filter nodes directly when all its frames have one size.
    fn size_nodes(members: &[Member], is_flat: bool, id_prefix: &str) -> Vec<ListingNode> {
        let mut sizes: BTreeMap<SizeKey, Vec<&Member>> = BTreeMap::new();
        for member in members {
            sizes
                .entry((
                    member.entry.width,
                    member.entry.height,
                    member.entry.channel_count,
                ))
                .or_default()
                .push(member);
        }
        // The larger first; equal areas by width, height and channels ascending.
        let mut ordered: Vec<SizeKey> = sizes.keys().copied().collect();
        ordered.sort_by(|a, b| {
            (b.0 * b.1)
                .cmp(&(a.0 * a.1))
                .then(a.0.cmp(&b.0))
                .then(a.1.cmp(&b.1))
                .then(a.2.cmp(&b.2))
        });
        let nodes: Vec<SizeNode> = ordered
            .into_iter()
            .map(|size| {
                let size_id = format!("{id_prefix}/{}x{}x{}", size.0, size.1, size.2);
                let filters = Self::filter_nodes(&sizes[&size], is_flat, &size_id);
                (size, size_id, filters)
            })
            .collect();
        if nodes.len() <= 1 {
            return nodes
                .into_iter()
                .next()
                .map_or_else(Vec::new, |(_, _, filters)| filters);
        }
        nodes
            .into_iter()
            .map(|(size, id, filters)| {
                let channels = if size.2 == 1 { "" } else { " · RGB" };
                ListingNode {
                    id,
                    level: NodeLevel::Size,
                    title: format!("{}×{}{channels}", size.0, size.1),
                    count: sizes[&size].len(),
                    children: filters,
                    rows: Vec::new(),
                    scope: None,
                    is_excluded: false,
                }
            })
            .collect()
    }

    fn filter_nodes(members: &[&Member], is_flat: bool, id_prefix: &str) -> Vec<ListingNode> {
        let mut filters: BTreeMap<Option<String>, Vec<&Member>> = BTreeMap::new();
        for member in members {
            filters
                .entry(
                    StackingSession::filter_label(member.entry.filter.as_deref())
                        .map(|label| label.to_lowercase()),
                )
                .or_default()
                .push(member);
        }
        let mut ordered: Vec<Option<String>> = filters.keys().cloned().collect();
        ordered.sort_by(|lhs, rhs| match (lhs, rhs) {
            (Some(a), Some(b)) => localized_standard_compare(a, b),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        });
        ordered
            .into_iter()
            .map(|key| {
                let filter_id = format!("{id_prefix}/{}", key.as_deref().unwrap_or(""));
                let of_filter = &filters[&key];
                let title = of_filter
                    .iter()
                    .find_map(|member| {
                        StackingSession::filter_label(member.entry.filter.as_deref())
                    })
                    .unwrap_or_else(|| StackingSession::NO_FILTER_NAME.to_string());
                ListingNode {
                    children: Self::exposure_nodes(of_filter, is_flat, &filter_id),
                    count: of_filter.len(),
                    id: filter_id,
                    level: NodeLevel::Filter,
                    title,
                    rows: Vec::new(),
                    scope: None,
                    is_excluded: false,
                }
            })
            .collect()
    }

    fn exposure_nodes(members: &[&Member], is_flat: bool, id_prefix: &str) -> Vec<ListingNode> {
        let none = StackingSession::NO_EXPOSURE_NAME;
        let leaf = |id: String, title: String, of: &[&Member]| ListingNode {
            id,
            level: NodeLevel::Exposure,
            title,
            count: of.len(),
            children: Vec::new(),
            rows: of.iter().map(|member| member.row.clone()).collect(),
            scope: None,
            is_excluded: false,
        };
        if is_flat {
            let times: Vec<f64> = members
                .iter()
                .filter_map(|member| member.entry.exposure_time)
                .collect();
            let title = if times.is_empty() {
                none.to_string()
            } else {
                Self::exposure_range_text(&times)
            };
            return vec![leaf(format!("{id_prefix}/flats"), title, members)];
        }
        let mut by_label: BTreeMap<Option<String>, Vec<&Member>> = BTreeMap::new();
        for member in members {
            by_label
                .entry(StackingSession::exposure_label(member.entry.exposure_time))
                .or_default()
                .push(member);
        }
        let number = |label: &str| label.parse::<f64>().unwrap_or(0.0);
        let mut ordered: Vec<Option<String>> = by_label.keys().cloned().collect();
        ordered.sort_by(|lhs, rhs| match (lhs, rhs) {
            (Some(a), Some(b)) => number(a).total_cmp(&number(b)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        });
        ordered
            .into_iter()
            .map(|label| {
                let of_label = &by_label[&label];
                let title = label
                    .as_deref()
                    .map_or_else(|| none.to_string(), StackingSession::exposure_text_of_label);
                leaf(
                    format!("{id_prefix}/{}", label.as_deref().unwrap_or("")),
                    title,
                    of_label,
                )
            })
            .collect()
    }

    /// "0.05 s" for one time, "1.50–1.64 s" for a range; both ends get the same number of decimals.
    pub fn exposure_range_text(times: &[f64]) -> String {
        let (Some(low), Some(high)) = (
            times.iter().copied().min_by(f64::total_cmp),
            times.iter().copied().max_by(f64::total_cmp),
        ) else {
            return String::new();
        };
        if StackingSession::exposure_label(Some(low)) == StackingSession::exposure_label(Some(high))
        {
            return StackingSession::exposure_text(low);
        }
        let decimals = [low, high]
            .iter()
            .map(|value| {
                StackingSession::exposure_label(Some(*value))
                    .and_then(|label| label.split_once('.').map(|(_, fraction)| fraction.len()))
                    .unwrap_or(0)
            })
            .max()
            .unwrap_or(0);
        format!("{low:.decimals$}–{high:.decimals$} s")
    }

    /// The line under the project's name: "112 frames · 4 groups", or how many of the frames are missing instead of the groups.
    /// Missing frames count as frames; unsorted ones are a group.
    pub fn summary_of(project: &FrameProject) -> String {
        let missing = project.missing.len();
        let total = project.session.total_count() + missing;
        if total == 0 {
            return tr("No frames");
        }
        let second = if missing > 0 {
            if missing == 1 {
                tr("1 missing")
            } else {
                trf("%lld missing", &[&missing])
            }
        } else {
            let groups = FrameGroup::ALL
                .into_iter()
                .filter(|group| !project.session[*group].is_empty())
                .count();
            if groups == 1 {
                tr("1 group")
            } else {
                trf("%lld groups", &[&groups])
            }
        };
        let frames = if total == 1 {
            tr("1 frame")
        } else {
            trf("%lld frames", &[&total])
        };
        trf("%1$@ · %2$@", &[&frames, &second])
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}
