//! Ported from `CompareGroupTests` (SwiftPM, SidereaSessionTests, SIDEREA-159): the windows that compare the results of the stack
//! variants share their view, and one of them can blink through the images.

use std::collections::HashMap;

use stack_core::{DisplayStretch, StretchChannel};
use stack_session::{BlinkSequence, CompareGroup, CompareGroups, LinkedView, ViewState};
use uuid::Uuid;

fn ids() -> Vec<Uuid> {
    (0..4).map(|_| Uuid::new_v4()).collect()
}

fn zoomed() -> LinkedView {
    LinkedView::new(ViewState {
        magnification: 2.0,
        is_fit: false,
        center_x: 0.25,
        center_y: 0.75,
    })
}

fn fitted() -> LinkedView {
    LinkedView::new(ViewState {
        magnification: 0.4,
        is_fit: true,
        center_x: 0.5,
        center_y: 0.5,
    })
}

fn stretch() -> DisplayStretch {
    DisplayStretch {
        channels: vec![StretchChannel {
            shadows: 0.01,
            midtones: 0.2,
            highlights: 0.9,
        }],
    }
}

fn none() -> HashMap<Uuid, LinkedView> {
    HashMap::new()
}

fn keys(map: &HashMap<Uuid, LinkedView>) -> Vec<Uuid> {
    let mut keys: Vec<Uuid> = map.keys().copied().collect();
    keys.sort_unstable();
    keys
}

fn sorted(mut ids: Vec<Uuid>) -> Vec<Uuid> {
    ids.sort_unstable();
    ids
}

#[test]
fn a_group_needs_two_different_windows() {
    let ids = ids();
    assert!(CompareGroup::new(&[]).is_none());
    assert!(CompareGroup::new(&[ids[0]]).is_none());
    assert!(CompareGroup::new(&[ids[0], ids[0]]).is_none());
    assert_eq!(
        CompareGroup::new(&[ids[0], ids[1], ids[0]])
            .unwrap()
            .windows(),
        [ids[0], ids[1]]
    );
}

#[test]
fn setting_the_view_of_one_window_gives_the_others_the_same_zoom_center_and_stretch() {
    let ids = ids();
    let mut group = CompareGroup::new(&ids[0..3]).unwrap();
    let view = LinkedView {
        view: ViewState {
            magnification: 1.5,
            is_fit: false,
            center_x: 0.3,
            center_y: 0.6,
        },
        stretch: Some(stretch()),
    };

    let follows = group.set(&view, ids[1], &none());

    assert_eq!(keys(&follows), sorted(vec![ids[0], ids[2]]));
    assert!(follows.values().all(|value| *value == view));
    assert_eq!(follows[&ids[0]].view.center_x, 0.3);
    assert_eq!(follows[&ids[0]].stretch, Some(stretch()));
    assert_eq!(group.shared(), Some(&view));
}

#[test]
fn a_window_that_already_shows_the_view_is_not_told_again() {
    let ids = ids();
    let mut group = CompareGroup::new(&ids[0..3]).unwrap();
    let current = HashMap::from([(ids[1], zoomed()), (ids[2], fitted())]);
    let follows = group.set(&zoomed(), ids[0], &current);
    assert_eq!(keys(&follows), vec![ids[2]]);
}

#[test]
fn unlinked_windows_no_longer_follow_and_linking_again_takes_the_view_of_the_clicked_window() {
    let ids = ids();
    let mut group = CompareGroup::new(&ids[0..3]).unwrap();
    group.unlink();
    let ignored = group.set(&zoomed(), ids[0], &none());
    assert!(!group.is_linked() && ignored.is_empty());

    let follows = group.link(ids[2], &fitted(), &none());
    assert!(group.is_linked());
    assert_eq!(keys(&follows), sorted(vec![ids[0], ids[1]]));
    assert_eq!(follows[&ids[0]], fitted());
}

#[test]
fn a_window_outside_the_group_changes_nothing() {
    let ids = ids();
    let mut group = CompareGroup::new(&ids[0..2]).unwrap();
    let setting = group.set(&zoomed(), ids[3], &none());
    let linking = group.link(ids[3], &zoomed(), &none());
    assert!(setting.is_empty() && linking.is_empty() && group.shared().is_none());
}

#[test]
fn a_group_ends_when_only_one_window_is_left() {
    let ids = ids();
    let group = CompareGroup::new(&ids[0..3]).unwrap();
    let smaller = group.removing(ids[0]).unwrap();
    assert_eq!(smaller.windows(), [ids[1], ids[2]]);
    assert!(smaller.removing(ids[1]).is_none());
}

#[test]
fn a_window_is_in_one_group_at_most() {
    let ids = ids();
    let mut groups = CompareGroups::new();
    let first = groups.form(&[ids[0], ids[1], ids[2]]).unwrap();
    assert_eq!(groups.group_containing(ids[1]), Some(&first));
    assert!(groups.group_containing(ids[3]).is_none());

    // Forming another with a window of the first takes it out of that one.
    groups.form(&[ids[2], ids[3]]);
    assert_eq!(
        groups.group_containing(ids[2]).unwrap().windows(),
        [ids[2], ids[3]]
    );
    assert_eq!(
        groups.group_containing(ids[0]).unwrap().windows(),
        [ids[0], ids[1]]
    );
    // A group left with one window is dissolved.
    groups.remove(ids[1]);
    assert!(groups.group_containing(ids[0]).is_none() && groups.groups().len() == 1);
    assert!(groups.form(&[ids[0]]).is_none());
}

#[test]
fn the_view_of_a_window_reaches_only_its_own_group() {
    let ids = ids();
    let mut groups = CompareGroups::new();
    groups.form(&[ids[0], ids[1]]);
    groups.form(&[ids[2], ids[3]]);

    let reached = groups.set(&zoomed(), ids[0], &none());
    assert_eq!(keys(&reached), vec![ids[1]]);
    groups.unlink(ids[2]);
    let unlinked = groups.set(&zoomed(), ids[3], &none());
    let stranger = groups.set(&zoomed(), Uuid::new_v4(), &none());
    assert!(unlinked.is_empty() && stranger.is_empty());
}

// MARK: BlinkSequenceTests

fn blink(order: &[Uuid]) -> BlinkSequence {
    BlinkSequence::new(order, None, BlinkSequence::DEFAULT_INTERVAL, true).unwrap()
}

#[test]
fn blinking_needs_two_different_images() {
    let ids = ids();
    assert!(BlinkSequence::new(&[ids[0]], None, 1.0, true).is_none());
    assert!(BlinkSequence::new(&[ids[0], ids[0]], None, 1.0, true).is_none());
}

#[test]
fn the_images_follow_each_other_in_the_order_of_the_group_and_go_round() {
    let ids = ids();
    let mut blink = blink(&ids[0..3]);
    assert_eq!(blink.current(), ids[0]);
    let forward = [blink.next(), blink.next(), blink.next(), blink.next()];
    assert_eq!(forward, [ids[1], ids[2], ids[0], ids[1]]);
    let backward = [blink.previous(), blink.previous(), blink.previous()];
    assert_eq!(backward, [ids[0], ids[2], ids[1]]);
}

#[test]
fn it_starts_with_the_image_that_is_shown() {
    let ids = ids();
    assert_eq!(
        BlinkSequence::new(&ids[0..3], Some(ids[2]), 1.0, true)
            .unwrap()
            .current(),
        ids[2]
    );
    assert_eq!(
        BlinkSequence::new(&ids[0..3], Some(ids[3]), 1.0, true)
            .unwrap()
            .current(),
        ids[0]
    );
}

#[test]
fn the_interval_stays_between_half_a_second_and_two_seconds() {
    let ids = ids();
    let mut blink = BlinkSequence::new(&ids[0..2], None, 10.0, true).unwrap();
    assert_eq!(blink.interval(), 2.0);
    blink.set_interval(0.1);
    assert_eq!(blink.interval(), 0.5);
    blink.set_interval(1.25);
    assert_eq!(blink.interval(), 1.25);
    blink.set_interval(f64::NAN);
    assert_eq!(blink.interval(), BlinkSequence::DEFAULT_INTERVAL);
    blink.set_interval(f64::NEG_INFINITY);
    assert_eq!(blink.interval(), 0.5);
    assert_eq!(BlinkSequence::clamped(f64::INFINITY), 2.0);
}

#[test]
fn space_stops_the_blink_on_the_image_shown_and_starts_it_again() {
    let ids = ids();
    let mut blink = blink(&ids[0..3]);
    let first = blink.advance();
    assert_eq!(first, ids[1]);
    blink.toggle_running();
    let stopped = [blink.advance(), blink.advance()];
    assert!(!blink.is_running());
    assert_eq!(stopped, [ids[1], ids[1]]);
    blink.toggle_running();
    assert_eq!(blink.advance(), ids[2]);
}

#[test]
fn an_image_that_leaves_the_group_leaves_the_blink_and_the_shown_one_stays_shown() {
    let ids = ids();
    let mut blink = BlinkSequence::new(&ids[0..4], Some(ids[2]), 1.0, true).unwrap();
    assert_eq!(blink.removing(ids[0]).unwrap().current(), ids[2]);
    assert_eq!(blink.removing(ids[3]).unwrap().current(), ids[2]);
    // The image shown goes: the next one takes its place.
    assert_eq!(blink.removing(ids[2]).unwrap().current(), ids[3]);
    assert!(
        blink
            .removing(ids[2])
            .unwrap()
            .removing(ids[0])
            .unwrap()
            .removing(ids[1])
            .is_none()
    );
    assert_eq!(blink.removing(Uuid::new_v4()), Some(blink.clone()));
    blink.next();
    let after_removal = blink.removing(ids[3]);
    assert_eq!(blink.current(), ids[3]);
    assert_eq!(after_removal.unwrap().current(), ids[0]);
}

// MARK: CompareGroupsRulesTests

#[test]
fn the_results_of_one_filter_are_compared_where_there_are_at_least_two() {
    let (l1, l2, r1, g1, g2, g3) = (
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    let l = || Some("L".to_owned());

    let comparisons = CompareGroups::comparisons(&[
        (l(), l1),
        (Some("R".to_owned()), r1),
        (l(), l2),
        (None, g1),
        (None, g2),
        (None, g3),
    ]);

    // R has one result: no variant changed it, so it is compared with nothing. The order of the windows and of the filters is kept.
    assert_eq!(comparisons, vec![vec![l1, l2], vec![g1, g2, g3]]);
    assert!(CompareGroups::comparisons(&[(l(), l1)]).is_empty());
}

#[test]
fn a_group_formed_with_a_lead_shares_its_stretch_while_linked_and_not_after_unlinking() {
    let ids = ids();
    let mut groups = CompareGroups::new();
    let lead = LinkedView {
        view: ViewState {
            magnification: 1.0,
            is_fit: true,
            center_x: 0.5,
            center_y: 0.5,
        },
        stretch: Some(stretch()),
    };

    let group = groups.form_with_lead(&[ids[0], ids[1]], &lead);

    assert_eq!(group.unwrap().shared(), Some(&lead));
    assert_eq!(groups.shared_stretch(ids[1]), Some(stretch()));
    assert_eq!(groups.shared_stretch(ids[3]), None);
    groups.unlink(ids[0]);
    assert_eq!(groups.shared_stretch(ids[1]), None);
    assert!(groups.form_with_lead(&[ids[2]], &lead).is_none());
}

#[test]
fn only_the_active_window_of_a_linked_group_leads() {
    let ids = ids();
    let mut groups = CompareGroups::new();
    groups.form(&[ids[0], ids[1]]);

    assert!(groups.leads(ids[0], Some(ids[0])));
    assert!(!groups.leads(ids[1], Some(ids[0])));
    assert!(!groups.leads(ids[2], Some(ids[2])));
    assert!(groups.window_count(ids[1]) == 2 && groups.window_count(ids[2]) == 0);
    groups.unlink(ids[0]);
    assert!(!groups.leads(ids[0], Some(ids[0])));
}
