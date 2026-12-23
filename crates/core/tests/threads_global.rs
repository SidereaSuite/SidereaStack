//! The thread limit set before anything computed sizes rayon's global pool itself (SIDEREA-256), so that code which does not go
//! through `threads::install` is limited too. A process of its own: the global pool can be sized once.

use stack_core::threads;

#[test]
fn a_limit_set_at_launch_sizes_the_global_pool() {
    if threads::available() < 2 {
        return;
    }
    threads::set_limit(Some(1));
    assert_eq!(rayon::current_num_threads(), 1);
}
