//! The app's way to say that a stack ended while it was in the background (SIDEREA-259; Swift: `RunAttention`): one bounce (a flash of the
//! taskbar button where there is no Dock) and a badge until the person comes back. It asks for no permission, as a notification would. A
//! run that was cancelled ends by the person's own doing and says nothing. No Tauri types here: the platform is a `Dock`.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

/// What the platform shows: the badge on the Dock icon, the request for attention, and whether the app is the one in front.
pub trait Dock: Send + Sync {
    fn is_app_active(&self) -> bool;
    fn set_badge(&self, label: Option<&str>);
    fn request_attention(&self);
}

pub struct RunAttention {
    dock: Arc<dyn Dock>,
    /// The last run that was signalled, so the several events of one end say it once.
    signalled_run: AtomicU64,
    queue_was_working: AtomicBool,
    /// The badge is on, so a return of the person has something to clear.
    badge_shown: Mutex<bool>,
}

impl RunAttention {
    pub fn new(dock: Arc<dyn Dock>) -> RunAttention {
        RunAttention {
            dock,
            signalled_run: AtomicU64::new(0),
            queue_was_working: AtomicBool::new(false),
            badge_shown: Mutex::new(false),
        }
    }

    /// Looks at what the run and the queue announce to the window.
    pub fn observe(&self, event: &str, payload: &Value) {
        if event == super::run::EVENT {
            let run = payload.get("runId").and_then(Value::as_u64).unwrap_or(0);
            let succeeded = match payload.get("phase").and_then(Value::as_str) {
                Some("done") => true,
                Some("failed") => false,
                _ => return,
            };
            if self.signalled_run.swap(run, Ordering::SeqCst) != run {
                self.signal(succeeded);
            }
        } else if event == super::queue::EVENT {
            let working = payload
                .get("isWorking")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let was = self.queue_was_working.swap(working, Ordering::SeqCst);
            let entries = payload.get("entries").and_then(Value::as_array);
            let status_is = |entry: &Value, status: &str| {
                entry.get("status").and_then(Value::as_str) == Some(status)
            };
            let waits =
                entries.is_some_and(|all| all.iter().any(|entry| status_is(entry, "waiting")));
            // The queue is through: nothing waits any more. Whether anything failed in it decides the mark.
            if was && !working && !waits {
                let failed =
                    entries.is_some_and(|all| all.iter().any(|entry| status_is(entry, "failed")));
                self.signal(!failed);
            }
        }
    }

    fn signal(&self, succeeded: bool) {
        if self.dock.is_app_active() {
            return;
        }
        self.dock.set_badge(Some(if succeeded { "✓" } else { "!" }));
        *self
            .badge_shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        self.dock.request_attention();
    }

    /// The person is back.
    pub fn clear(&self) {
        let mut shown = self
            .badge_shown
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if std::mem::replace(&mut *shown, false) {
            self.dock.set_badge(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct FakeDock {
        active: AtomicBool,
        badge: Mutex<Option<String>>,
        bounces: AtomicU64,
    }

    impl Dock for FakeDock {
        fn is_app_active(&self) -> bool {
            self.active.load(Ordering::SeqCst)
        }
        fn set_badge(&self, label: Option<&str>) {
            *self.badge.lock().unwrap() = label.map(str::to_string);
        }
        fn request_attention(&self) {
            self.bounces.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn attention() -> (Arc<FakeDock>, RunAttention) {
        let dock = Arc::new(FakeDock::default());
        (Arc::clone(&dock), RunAttention::new(dock))
    }

    fn run(phase: &str, id: u64) -> Value {
        json!({"runId": id, "phase": phase})
    }

    fn queue(working: bool, statuses: &[&str]) -> Value {
        json!({
            "isWorking": working,
            "entries": statuses.iter().map(|status| json!({"status": status})).collect::<Vec<_>>(),
        })
    }

    #[test]
    fn a_run_that_ends_in_the_background_bounces_once_and_marks_the_icon() {
        let (dock, attention) = attention();
        attention.observe(super::super::run::EVENT, &run("running", 1));
        attention.observe(super::super::run::EVENT, &run("done", 1));
        attention.observe(super::super::run::EVENT, &run("done", 1));
        assert_eq!(dock.badge.lock().unwrap().as_deref(), Some("✓"));
        assert_eq!(
            dock.bounces.load(Ordering::SeqCst),
            1,
            "one bounce for one end"
        );
    }

    #[test]
    fn a_failed_run_is_marked_with_an_exclamation_mark() {
        let (dock, attention) = attention();
        attention.observe(super::super::run::EVENT, &run("failed", 2));
        assert_eq!(dock.badge.lock().unwrap().as_deref(), Some("!"));
    }

    #[test]
    fn nothing_happens_while_the_app_is_in_front_or_when_the_person_cancelled() {
        let (dock, attention) = attention();
        dock.active.store(true, Ordering::SeqCst);
        attention.observe(super::super::run::EVENT, &run("done", 3));
        dock.active.store(false, Ordering::SeqCst);
        attention.observe(super::super::run::EVENT, &run("cancelled", 4));
        assert_eq!(*dock.badge.lock().unwrap(), None);
        assert_eq!(dock.bounces.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn coming_back_takes_the_badge_away() {
        let (dock, attention) = attention();
        attention.observe(super::super::run::EVENT, &run("done", 5));
        attention.clear();
        assert_eq!(*dock.badge.lock().unwrap(), None);
    }

    #[test]
    fn the_queue_signals_when_it_is_through_not_between_two_projects() {
        let (dock, attention) = attention();
        attention.observe(
            super::super::queue::EVENT,
            &queue(true, &["running", "waiting"]),
        );
        attention.observe(
            super::super::queue::EVENT,
            &queue(false, &["finished", "waiting"]),
        );
        assert_eq!(dock.bounces.load(Ordering::SeqCst), 0, "a project waits");
        attention.observe(
            super::super::queue::EVENT,
            &queue(true, &["finished", "running"]),
        );
        attention.observe(
            super::super::queue::EVENT,
            &queue(false, &["finished", "failed"]),
        );
        assert_eq!(dock.badge.lock().unwrap().as_deref(), Some("!"));
        assert_eq!(dock.bounces.load(Ordering::SeqCst), 1);
    }
}
