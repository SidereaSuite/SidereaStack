//! Swift: `FrameTreeTests`. Frames are captured on the night of 20 April 2026 unless a test says otherwise.

use std::collections::BTreeSet;
use std::path::PathBuf;

use stack_core::ImageMetadata;
use stack_stacking::frame_listing::{
    FrameListing, ListingGroup, ListingItem, ListingNode, ListingRow, NodeLevel,
};
use stack_stacking::{FrameGroup, FrameInfo, FrameProject, MissingFrame, SessionFrame};

struct Spec {
    name: &'static str,
    filter: Option<&'static str>,
    exposure: Option<f64>,
    width: usize,
    height: usize,
    channels: usize,
    date_obs: Option<&'static str>,
}

fn frame(name: &'static str) -> Spec {
    Spec {
        name,
        filter: None,
        exposure: None,
        width: 6248,
        height: 4176,
        channels: 1,
        date_obs: Some("2026-04-20T22:00:00"),
    }
}

impl Spec {
    fn filter(mut self, filter: &'static str) -> Spec {
        self.filter = Some(filter);
        self
    }

    fn exposure(mut self, exposure: f64) -> Spec {
        self.exposure = Some(exposure);
        self
    }

    fn size(mut self, width: usize, height: usize) -> Spec {
        self.width = width;
        self.height = height;
        self
    }

    fn session_frame(&self) -> SessionFrame {
        SessionFrame::new(
            format!("/frames/{}.fits", self.name),
            FrameInfo {
                width: self.width,
                height: self.height,
                channel_count: self.channels,
                metadata: ImageMetadata {
                    exposure_time: self.exposure,
                    filter: self.filter.map(str::to_string),
                    date_obs: self.date_obs.map(str::to_string),
                    ..ImageMetadata::default()
                },
            },
        )
    }
}

fn project(frames: Vec<(Spec, FrameGroup)>, missing: Vec<MissingFrame>) -> FrameProject {
    let mut project = FrameProject::new("Tree");
    project.missing = missing;
    for (spec, group) in frames {
        project.session.restore(spec.session_frame(), group);
    }
    project
}

fn group(group: FrameGroup, project: &FrameProject) -> ListingGroup {
    FrameListing::groups_of(project)
        .into_iter()
        .find(|listed| listed.group == group)
        .expect("the group is listed")
}

fn titles(nodes: &[ListingNode]) -> Vec<&str> {
    nodes.iter().map(|node| node.title.as_str()).collect()
}

fn counts(nodes: &[ListingNode]) -> Vec<usize> {
    nodes.iter().map(|node| node.count).collect()
}

fn row_names(rows: &[ListingRow]) -> Vec<String> {
    rows.iter()
        .map(|row| row.url.file_name().unwrap().to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_group_is_split_by_session_then_size_then_filter_then_exposure_time() {
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("b").filter("CL").exposure(60.0), FrameGroup::Lights),
                (frame("c").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("d").filter("DB").exposure(180.0), FrameGroup::Lights),
                (frame("e").exposure(180.0), FrameGroup::Lights),
                (
                    frame("f").filter("CL").exposure(180.0).size(3000, 2000),
                    FrameGroup::Lights,
                ),
            ],
            vec![],
        ),
    );

    // One session, named by its night, with two sizes in it.
    assert_eq!(titles(&lights.nodes), ["20 Apr 2026"]);
    assert_eq!(lights.nodes[0].level, NodeLevel::Session);
    let session = &lights.nodes[0];
    // The larger size first.
    assert_eq!(titles(&session.children), ["6248×4176", "3000×2000"]);
    assert_eq!(counts(&session.children), [5, 1]);
    let big = &session.children[0];
    // Filters by name, the frames without one last.
    assert_eq!(titles(&big.children), ["CL", "DB", "No filter"]);
    assert_eq!(counts(&big.children), [3, 1, 1]);
    // Lights split by exact exposure time, shortest first.
    let clear = &big.children[0];
    assert_eq!(titles(&clear.children), ["60 s", "180 s"]);
    assert_eq!(counts(&clear.children), [1, 2]);
    assert_eq!(row_names(&clear.children[1].rows), ["a.fits", "c.fits"]);
    assert!(
        clear
            .children
            .iter()
            .all(|node| node.level == NodeLevel::Exposure)
    );
    assert_eq!(clear.level, NodeLevel::Filter);
    assert_eq!(big.level, NodeLevel::Size);
}

#[test]
fn flats_of_one_filter_are_one_exposure_node_shown_as_a_range() {
    let flats = group(
        FrameGroup::Flats,
        &project(
            vec![
                (frame("a").filter("DB").exposure(1.5), FrameGroup::Flats),
                (frame("b").filter("DB").exposure(1.64), FrameGroup::Flats),
                (frame("c").filter("DB").exposure(1.58), FrameGroup::Flats),
                (frame("d").filter("CL").exposure(0.05), FrameGroup::Flats),
                (frame("e").filter("CL").exposure(0.05), FrameGroup::Flats),
            ],
            vec![],
        ),
    );

    let filters = &flats.nodes[0].children;
    assert_eq!(titles(filters), ["CL", "DB"]);
    // One time stays one time, several become "1.50–1.64 s".
    assert_eq!(titles(&filters[0].children), ["0.05 s"]);
    assert_eq!(titles(&filters[1].children), ["1.50–1.64 s"]);
    assert_eq!(filters[1].children[0].rows.len(), 3);
}

#[test]
fn darks_and_bias_split_by_exact_exposure_time_like_lights() {
    let sample = project(
        vec![
            (frame("d1").exposure(120.0), FrameGroup::Darks),
            (frame("d2").exposure(180.0), FrameGroup::Darks),
            (frame("d3").exposure(120.0), FrameGroup::Darks),
            (frame("b1").exposure(0.0), FrameGroup::Bias),
            (frame("b2").exposure(0.001), FrameGroup::Bias),
        ],
        vec![],
    );

    assert_eq!(
        titles(&group(FrameGroup::Darks, &sample).nodes[0].children[0].children),
        ["120 s", "180 s"]
    );
    assert_eq!(
        titles(&group(FrameGroup::Bias, &sample).nodes[0].children[0].children),
        ["0 s", "0.001 s"]
    );
}

#[test]
fn frames_without_exposure_time_get_their_own_node_at_the_end() {
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a"), FrameGroup::Lights),
                (frame("b").exposure(30.0), FrameGroup::Lights),
            ],
            vec![],
        ),
    );

    assert_eq!(
        titles(&lights.nodes[0].children[0].children),
        ["30 s", "No exposure"]
    );
}

#[test]
fn missing_frames_sit_in_a_node_of_their_own_after_the_loaded_ones() {
    let gone = MissingFrame::new("/nowhere/gone.fits", FrameGroup::Lights);
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![(frame("a").exposure(30.0), FrameGroup::Lights)],
            vec![gone.clone()],
        ),
    );

    assert_eq!(
        lights
            .nodes
            .iter()
            .map(|node| node.level)
            .collect::<Vec<_>>(),
        [NodeLevel::Session, NodeLevel::Missing]
    );
    let last = lights.nodes.last().unwrap();
    assert_eq!(
        last.rows
            .iter()
            .map(|row| row.url.clone())
            .collect::<Vec<_>>(),
        [gone.url]
    );
    assert_eq!(last.count, 1);
    assert_eq!(lights.count(), 2);
}

#[test]
fn a_group_without_frames_has_no_nodes() {
    assert!(
        group(FrameGroup::Darks, &FrameProject::new("Empty"))
            .nodes
            .is_empty()
    );
}

fn leaves(node: &ListingNode) -> Vec<ListingRow> {
    if node.children.is_empty() {
        node.rows.clone()
    } else {
        node.children.iter().flat_map(leaves).collect()
    }
}

#[test]
fn every_frame_is_in_exactly_one_leaf_node() {
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("b").filter("DB").exposure(60.0), FrameGroup::Lights),
                (frame("c").exposure(30.0).size(10, 10), FrameGroup::Lights),
            ],
            vec![],
        ),
    );

    let in_leaves: Vec<ListingRow> = lights.nodes.iter().flat_map(leaves).collect();
    let leaf_urls: BTreeSet<PathBuf> = in_leaves.iter().map(|row| row.url.clone()).collect();
    let row_urls: BTreeSet<PathBuf> = lights.rows.iter().map(|row| row.url.clone()).collect();
    assert_eq!(leaf_urls, row_urls);
    assert_eq!(in_leaves.len(), 3);
}

fn ids(nodes: &[ListingNode]) -> Vec<String> {
    nodes
        .iter()
        .flat_map(|node| {
            let mut all = vec![node.id.clone()];
            all.extend(ids(&node.children));
            all
        })
        .collect()
}

#[test]
fn node_ids_are_unique_and_survive_a_change_of_the_other_frames() {
    let before = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("b").filter("DB").exposure(180.0), FrameGroup::Lights),
            ],
            vec![],
        ),
    );
    let after = group(
        FrameGroup::Lights,
        &project(
            vec![(frame("b").filter("DB").exposure(180.0), FrameGroup::Lights)],
            vec![],
        ),
    );

    let before_ids = ids(&before.nodes);
    let after_ids = ids(&after.nodes);
    assert_eq!(
        before_ids.iter().collect::<BTreeSet<_>>().len(),
        before_ids.len()
    );
    assert!(after_ids.iter().all(|id| before_ids.contains(id)));
    assert!(!after_ids.is_empty());
}

#[test]
fn the_items_list_every_open_node_with_its_children() {
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("b").filter("CL").exposure(60.0), FrameGroup::Lights),
            ],
            vec![],
        ),
    );

    let items = lights.items(&BTreeSet::new());
    // Session, filter, 60 s with its frame, 180 s with its frame.
    assert_eq!(items.len(), 6);
    let ListingItem::Header {
        header,
        depth,
        is_expanded,
    } = &items[0]
    else {
        panic!("no size header");
    };
    assert!(header.title == "20 Apr 2026" && header.count == 2 && *depth == 0 && *is_expanded);
    let ListingItem::Row { row, depth } = &items[3] else {
        panic!("no row");
    };
    assert!(row.url.file_name().unwrap() == "b.fits" && *depth == 3);
}

#[test]
fn a_collapsed_node_hides_everything_below_it() {
    let lights = group(
        FrameGroup::Lights,
        &project(
            vec![
                (frame("a").filter("CL").exposure(180.0), FrameGroup::Lights),
                (frame("b").filter("DB").exposure(180.0), FrameGroup::Lights),
            ],
            vec![],
        ),
    );
    let filter = lights.nodes[0].children[0].clone();
    let collapsed = BTreeSet::from([filter.id.clone()]);

    let items = lights.items(&collapsed);
    // Session, CL (closed), DB, 180 s, its frame.
    assert_eq!(items.len(), 5);
    let ListingItem::Header {
        header,
        is_expanded,
        ..
    } = &items[1]
    else {
        panic!("no filter header");
    };
    assert!(header.id == filter.id && !*is_expanded);
    assert_eq!(row_names(&lights.visible_rows(&collapsed)), ["b.fits"]);
    assert_eq!(
        row_names(&lights.visible_rows(&BTreeSet::new())),
        ["a.fits", "b.fits"]
    );
    assert_eq!(
        lights
            .items(&BTreeSet::from([lights.nodes[0].id.clone()]))
            .len(),
        1
    );
}
