//! Swift: `ProjectLogsTests`.

mod log_support;

use std::fs;

use log_support::TempDir;
use stack_stacking::ProjectFolder;
use stack_stacking::project_logs::ProjectLogs;

const DATE: i64 = 1_800_000_000;

#[test]
fn the_project_folder_creates_and_sizes_the_logs_folder() {
    let root = TempDir::new();
    let folder = ProjectFolder::new(root.path());

    folder.ensure_subfolders().unwrap();

    assert_eq!(folder.logs_url().file_name().unwrap(), "logs");
    assert!(folder.logs_url().exists());
    fs::write(folder.logs_url().join("stack-x.log"), [0u8; 12]).unwrap();
    assert_eq!(folder.size_breakdown().logs, 12);
    assert_eq!(folder.logs().url, folder.logs_url());
}

#[test]
fn writes_one_file_per_run_named_after_the_time_and_numbers_a_clash() {
    let root = TempDir::new();
    let logs = ProjectLogs::new(root.join("logs"));

    let first = logs.write("first run\n", DATE).unwrap();
    let second = logs.write("second run\n", DATE).unwrap();

    assert_eq!(first.extension().unwrap(), "log");
    assert!(
        first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("stack-20")
    );
    assert_eq!(
        first
            .file_name()
            .unwrap()
            .to_string_lossy()
            .replace(".log", "-2.log"),
        second.file_name().unwrap().to_string_lossy()
    );
    assert_eq!(fs::read_to_string(&first).unwrap(), "first run\n");
    assert_eq!(fs::read_to_string(&second).unwrap(), "second run\n");
}

#[test]
fn the_file_name_is_the_start_in_utc() {
    let root = TempDir::new();
    let logs = ProjectLogs::new(root.join("logs"));

    // 2027-01-15 08:00:00 UTC
    let file = logs.write("x\n", DATE).unwrap();

    assert_eq!(file.file_name().unwrap(), "stack-20270115-080000Z.log");
}

#[test]
fn a_run_reserves_its_file_up_front_and_another_run_in_the_same_second_gets_a_number() {
    let root = TempDir::new();
    let logs = ProjectLogs::new(root.join("logs"));

    let first = logs.reserve(DATE).unwrap();
    let second = logs.reserve(DATE).unwrap();

    assert!(first.exists());
    assert_eq!(fs::read(&first).unwrap().len(), 0);
    assert_eq!(second.file_name().unwrap(), "stack-20270115-080000Z-2.log");
    logs.replace(&first, "version 1\n").unwrap();
    logs.replace(&first, "version 2\n").unwrap();
    assert_eq!(fs::read_to_string(&first).unwrap(), "version 2\n");
    // The replacement leaves no temporary file behind.
    let names: Vec<_> = fs::read_dir(logs.url.clone())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}
