//! The thread limit (SIDEREA-256). The limit is process-wide state, so the tests take turns.

use std::collections::HashSet;
use std::sync::Mutex;
use std::thread::ThreadId;

use stack_core::{parallel, threads};

static TURN: Mutex<()> = Mutex::new(());

/// Takes the turn and makes sure rayon's global pool exists at its default size, as in an app that has already computed something.
fn turn() -> std::sync::MutexGuard<'static, ()> {
    let guard = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    rayon::current_num_threads();
    threads::set_limit(None);
    guard
}

/// The threads `parallel::perform` runs its ranges on.
fn threads_used() -> usize {
    let seen = Mutex::new(HashSet::<ThreadId>::new());
    parallel::perform(4000, |_| {
        // Long enough that one fast thread cannot take every range before the others wake up.
        std::thread::sleep(std::time::Duration::from_millis(2));
        seen.lock().unwrap().insert(std::thread::current().id());
    });
    seen.into_inner().unwrap().len()
}

#[test]
fn without_a_limit_all_cores_are_in_use() {
    let _turn = turn();
    assert_eq!(threads::limit(), threads::available());
    assert_eq!(
        threads::install(rayon::current_num_threads),
        threads::available()
    );
}

#[test]
fn a_limit_set_after_the_pool_exists_reaches_install() {
    let _turn = turn();
    if threads::available() < 2 {
        return;
    }
    assert_eq!(threads::set_limit(Some(1)), 1);
    assert_eq!(threads::limit(), 1);
    assert_eq!(threads::install(rayon::current_num_threads), 1);
    // Back to all cores: the next calculation is on the global pool again.
    threads::set_limit(None);
    assert_eq!(
        threads::install(rayon::current_num_threads),
        threads::available()
    );
}

#[test]
fn the_ranges_of_parallel_run_on_no_more_threads_than_the_limit() {
    let _turn = turn();
    if threads::available() < 2 {
        return;
    }
    assert!(
        threads_used() > 1,
        "the unlimited run should use several threads"
    );
    threads::set_limit(Some(2));
    assert!(threads_used() <= 2);
    threads::set_limit(Some(1));
    assert_eq!(threads_used(), 1);
}

#[test]
fn a_limit_is_kept_between_one_and_the_cores() {
    let _turn = turn();
    assert_eq!(threads::set_limit(Some(0)), 1);
    assert_eq!(threads::limit(), 1);
    assert_eq!(threads::set_limit(Some(10_000)), threads::available());
    assert_eq!(threads::limit(), threads::available());
}

#[test]
fn a_nested_install_stays_on_the_pool_of_the_limit() {
    let _turn = turn();
    if threads::available() < 2 {
        return;
    }
    threads::set_limit(Some(1));
    let inner = threads::install(|| threads::install(rayon::current_num_threads));
    assert_eq!(inner, 1);
}
