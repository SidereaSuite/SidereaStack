//! Swift: `ProjectFolderSizeTests` and `RecentProjectsTests`.

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use common::{FakeBookmarks, TempDir};
use stack_stacking::{
    FolderSize, FrameProject, NoBookmarks, ProjectFolder, RecentProject, RecentProjects,
    SizeBreakdown, SizePart,
};

fn bytes(path: &std::path::Path, count: usize) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, vec![0u8; count]).unwrap();
}

#[test]
fn counts_every_file_below_the_project_folder() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());
    folder.ensure_subfolders().unwrap();
    bytes(&folder.manifest_url(), 10);
    bytes(&folder.cache_url().join("align.fits"), 30);
    bytes(&folder.masters_url().join("master-dark.fits"), 5);
    bytes(&folder.results_url().join("nested/stack.fits"), 7);

    assert_eq!(folder.size_breakdown().total(), 52);
}

#[test]
fn breaks_the_size_down_by_subfolder() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());
    folder.ensure_subfolders().unwrap();
    bytes(&folder.manifest_url(), 10);
    bytes(&folder.cache_url().join("align.fits"), 30);
    bytes(&folder.cache_url().join("history/step.fits"), 3);
    bytes(&folder.masters_url().join("master-dark.fits"), 5);
    bytes(&folder.results_url().join("stack.fits"), 7);
    bytes(&folder.export_url().join("out.tiff"), 11);
    bytes(&folder.logs_url().join("stack.log"), 13);
    bytes(&root.join("stray/note.txt"), 2);

    let breakdown = folder.size_breakdown();

    assert_eq!(breakdown.cache, 33);
    assert_eq!(breakdown.masters, 5);
    assert_eq!(breakdown.results, 7);
    assert_eq!(breakdown.export, 11);
    assert_eq!(breakdown.logs, 13);
    assert_eq!(breakdown.other, 12);
    assert_eq!(breakdown.total(), 81);
    assert_eq!(breakdown.total(), FolderSize::bytes(root.path()));
}

#[test]
fn a_missing_folder_has_an_empty_breakdown() {
    let root = TempDir::new();
    assert_eq!(
        ProjectFolder::new(root.join("nothing")).size_breakdown(),
        SizeBreakdown::default()
    );
}

#[test]
fn a_folder_without_files_is_empty() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());
    folder.ensure_subfolders().unwrap();
    assert_eq!(folder.size_breakdown().total(), 0);
}

#[test]
fn a_missing_folder_is_empty() {
    let root = TempDir::new();
    assert_eq!(FolderSize::bytes(&root.join("nothing")), 0);
}

#[test]
fn a_cancelled_measurement_stops_before_counting_any_file() {
    let root = TempDir::new();
    for name in ["a.fits", "b.fits", "c.fits"] {
        bytes(&root.join(name), 10);
    }
    assert_eq!(FolderSize::bytes(root.path()), 30);

    assert_eq!(FolderSize::bytes_cancellable(root.path(), &|| true), 0);
}

#[cfg(unix)]
#[test]
fn a_symbolic_link_is_not_counted() {
    let root = TempDir::new();
    let target = root.join("frame.fits");
    bytes(&target, 40);
    std::os::unix::fs::symlink(&target, root.join("link.fits")).unwrap();

    assert_eq!(FolderSize::bytes(root.path()), 40);
}

#[cfg(unix)]
#[test]
fn the_breakdown_counts_no_symbolic_link_to_a_file_or_a_folder() {
    let root = TempDir::new();
    let outside = root.join("frames");
    bytes(&outside.join("light.fits"), 40);
    let folder = ProjectFolder::new(root.join("project"));
    folder.ensure_subfolders().unwrap();
    bytes(&folder.manifest_url(), 10);
    std::os::unix::fs::symlink(outside.join("light.fits"), folder.url.join("light.fits")).unwrap();
    std::os::unix::fs::symlink(&outside, folder.url.join("frames")).unwrap();
    std::os::unix::fs::symlink(&outside, folder.cache_url().join("frames")).unwrap();

    let breakdown = folder.size_breakdown();

    assert_eq!(breakdown.other, 10);
    assert_eq!(breakdown.cache, 0);
    assert_eq!(breakdown.total(), 10);
}

#[test]
fn a_cancelled_breakdown_stops_before_counting_any_entry() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());
    folder.ensure_subfolders().unwrap();
    bytes(&folder.manifest_url(), 10);
    bytes(&folder.cache_url().join("align.fits"), 30);
    assert_eq!(folder.size_breakdown().total(), 40);

    assert_eq!(
        folder.size_breakdown_cancellable(&|| true),
        SizeBreakdown::default()
    );
}

#[test]
fn the_breakdown_lists_its_folders_in_display_order_without_the_rest() {
    let breakdown = SizeBreakdown {
        cache: 1,
        masters: 2,
        results: 3,
        export: 4,
        logs: 5,
        other: 6,
    };

    assert_eq!(
        breakdown
            .parts()
            .iter()
            .map(|(part, _)| *part)
            .collect::<Vec<_>>(),
        vec![
            SizePart::Cache,
            SizePart::Masters,
            SizePart::Results,
            SizePart::Export,
            SizePart::Logs
        ]
    );
    assert_eq!(
        breakdown
            .parts()
            .iter()
            .map(|(_, bytes)| *bytes)
            .collect::<Vec<_>>(),
        vec![1, 2, 3, 4, 5]
    );
}

// MARK: RecentProjectsTests

fn project(name: &str) -> RecentProject {
    RecentProject::new(format!("/projects/{name}"), name)
}

fn names(recents: &RecentProjects) -> Vec<&str> {
    recents
        .entries()
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

#[test]
fn puts_the_newest_first_and_lists_a_folder_once() {
    let mut recents = RecentProjects::default();
    recents.opened(project("M31"), None);
    recents.opened(project("M42"), None);
    recents.opened(
        RecentProject {
            bookmark: Some(vec![1]),
            ..RecentProject::new("/projects/M31", "M31 renamed")
        },
        None,
    );

    assert_eq!(names(&recents), vec!["M31 renamed", "M42"]);
    assert_eq!(recents.entries()[0].bookmark, Some(vec![1]));
}

#[test]
fn a_folder_opened_from_an_entry_with_another_path_replaces_that_entry() {
    let mut recents = RecentProjects::new(vec![project("M31"), project("M42")]);

    // The folder of M31 was moved; its bookmark found it at the new path.
    recents.opened(
        RecentProject::new("/archive/M31", "M31"),
        Some("/projects/M31"),
    );

    assert_eq!(
        recents
            .entries()
            .iter()
            .map(|entry| entry.path.as_str())
            .collect::<Vec<_>>(),
        vec!["/archive/M31", "/projects/M42"]
    );
}

#[test]
fn continues_with_the_newest_project_whose_folder_is_still_there() {
    let recents = RecentProjects::new(vec![project("A"), project("B"), project("C")]);
    let gone = |paths: &[&str]| {
        paths
            .iter()
            .map(|path| path.to_string())
            .collect::<BTreeSet<String>>()
    };

    assert_eq!(
        recents
            .last_available(&gone(&[]))
            .map(|entry| entry.name.as_str()),
        Some("A")
    );
    assert_eq!(
        recents
            .last_available(&gone(&["/projects/A"]))
            .map(|entry| entry.name.as_str()),
        Some("B")
    );
    assert_eq!(
        recents
            .last_available(&gone(&["/projects/A", "/projects/B"]))
            .map(|entry| entry.name.as_str()),
        Some("C")
    );
    assert!(
        recents
            .last_available(&gone(&["/projects/A", "/projects/B", "/projects/C"]))
            .is_none()
    );
    assert!(
        RecentProjects::default()
            .last_available(&gone(&[]))
            .is_none()
    );
}

#[test]
fn a_menu_names_the_folder_only_where_two_projects_share_a_name() {
    let recents = RecentProjects::new(vec![
        RecentProject::new("/Users/ann/Astro/2026/M31", "M31"),
        RecentProject::new("/Volumes/Data/2025/M31", "M31"),
        RecentProject::new("/Users/ann/Astro/M42", "M42"),
    ]);

    assert_eq!(
        recents
            .entries()
            .iter()
            .map(|entry| recents.menu_title(entry, "/Users/ann"))
            .collect::<Vec<_>>(),
        vec!["M31 — ~/Astro/2026", "M31 — /Volumes/Data/2025", "M42"]
    );
}

#[test]
fn a_menu_names_the_root_folder_as_a_slash() {
    let recents = RecentProjects::new(vec![
        RecentProject::new("/M31", "M31"),
        RecentProject::new("/Data/M31", "M31"),
    ]);

    assert_eq!(
        recents
            .entries()
            .iter()
            .map(|entry| recents.menu_title(entry, "/Users/ann"))
            .collect::<Vec<_>>(),
        vec!["M31 — /", "M31 — /Data"]
    );
}

#[test]
fn keeps_only_the_last_ten() {
    let mut recents = RecentProjects::default();
    for index in 1..=12 {
        recents.opened(project(&format!("P{index}")), None);
    }

    assert_eq!(recents.entries().len(), 10);
    assert_eq!(
        recents.entries().first().map(|entry| entry.name.as_str()),
        Some("P12")
    );
    assert_eq!(
        recents.entries().last().map(|entry| entry.name.as_str()),
        Some("P3")
    );
    assert_eq!(
        RecentProjects::new(
            (1..=15)
                .map(|index| project(&format!("Q{index}")))
                .collect()
        )
        .entries()
        .len(),
        10
    );
}

#[test]
fn removes_by_path() {
    let mut recents = RecentProjects::new(vec![project("A"), project("B")]);
    recents.remove("/projects/A");
    assert_eq!(names(&recents), vec!["B"]);
}

#[test]
fn survives_encoding_and_treats_garbage_as_empty() {
    let recents = RecentProjects::new(vec![
        RecentProject {
            bookmark: Some(vec![7, 8]),
            ..RecentProject::new("/projects/A", "A")
        },
        project("B"),
    ]);
    assert_eq!(
        RecentProjects::decoding(&recents.encoded().unwrap()),
        recents
    );
    assert!(RecentProjects::decoding(b"not json").entries().is_empty());
}

#[test]
fn keeps_the_date_of_the_last_opening_and_reads_a_list_written_without_one() {
    // Swift writes a `Date` as seconds since 2001-01-01.
    let reference_seconds = 800_000_000;
    let opened = reference_seconds + 978_307_200;
    let recents = RecentProjects::new(vec![RecentProject {
        last_opened: Some(opened),
        ..RecentProject::new("/projects/A", "A")
    }]);
    let data = recents.encoded().unwrap();
    assert_eq!(
        RecentProjects::decoding(&data).entries()[0].last_opened,
        Some(opened)
    );
    let json: serde_json::Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(json[0]["lastOpened"], 800_000_000.0);

    let decoded = RecentProjects::decoding(br#"[{"path":"/projects/B","name":"B"}]"#);
    assert_eq!(names(&decoded), vec!["B"]);
    assert_eq!(decoded.entries()[0].last_opened, None);
}

#[test]
fn reads_what_swift_wrote() {
    // A list as `JSONEncoder` writes it: bookmark as base64, a fractional date.
    let swift =
        br#"[{"path":"/projects/A","name":"A","bookmark":"BwA=","lastOpened":800000000.5}]"#;
    let decoded = RecentProjects::decoding(swift);
    assert_eq!(decoded.entries()[0].bookmark, Some(vec![7, 0]));
    assert_eq!(
        decoded.entries()[0].last_opened,
        Some(800_000_001 + 978_307_200)
    );
}

#[test]
fn finds_a_folder_by_its_path_and_marks_ones_without_manifest_or_folder_as_gone() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.join("Orion"));
    FrameProject::create(&folder, "Orion", &NoBookmarks).unwrap();

    let entry = RecentProject::new(folder.url.to_string_lossy(), "Orion");
    assert_eq!(
        entry.folder(&NoBookmarks).map(|found| found.url),
        Some(folder.url.clone())
    );

    // A folder that exists but holds no manifest is not a project (any more).
    let emptied = ProjectFolder::new(root.join("Empty"));
    fs::create_dir_all(&emptied.url).unwrap();
    assert!(
        RecentProject::new(emptied.url.to_string_lossy(), "Empty")
            .folder(&NoBookmarks)
            .is_none()
    );
    assert!(
        RecentProject::new(root.join("Gone").to_string_lossy(), "Gone")
            .folder(&NoBookmarks)
            .is_none()
    );
}

#[test]
fn the_bookmark_comes_before_the_path_and_an_unusable_one_falls_back_to_it() {
    let root = TempDir::new();
    let old = ProjectFolder::new(root.join("Old"));
    FrameProject::create(&old, "Old", &NoBookmarks).unwrap();
    let entry = RecentProject {
        bookmark: Some(old.url.to_string_lossy().as_bytes().to_vec()),
        ..RecentProject::new(old.url.to_string_lossy(), "Old")
    };

    // The folder moves; the bookmark knows where it is now, the path leads nowhere.
    let new = ProjectFolder::new(root.join("New"));
    fs::rename(&old.url, &new.url).unwrap();
    let moved_to = |target: &ProjectFolder| FakeBookmarks {
        moved: [(old.url.to_string_lossy().into_owned(), target.url.clone())].into(),
    };
    assert_eq!(
        entry.folder(&moved_to(&new)).map(|found| found.url),
        Some(new.url.clone())
    );
    assert!(entry.folder(&NoBookmarks).is_none());

    // A bookmark that cannot be resolved falls back to the path, which is right again after moving back.
    fs::rename(&new.url, &old.url).unwrap();
    let stale = RecentProject {
        bookmark: Some(b"/nowhere/at/all".to_vec()),
        ..RecentProject::new(old.url.to_string_lossy(), "Old")
    };
    assert_eq!(
        stale
            .folder(&FakeBookmarks::default())
            .map(|found| found.url),
        Some(old.url.clone())
    );

    // The bookmark wins even while the path still names a project: the folder at the bookmark is the one opened.
    let other = ProjectFolder::new(root.join("Other"));
    FrameProject::create(&other, "Other", &NoBookmarks).unwrap();
    assert_eq!(
        entry.folder(&moved_to(&other)).map(|found| found.url),
        Some(other.url.clone())
    );
    let _ = PathBuf::new();
}
