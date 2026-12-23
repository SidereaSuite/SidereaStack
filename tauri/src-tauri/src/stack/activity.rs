//! Which long job of the open project is running (SIDEREA-259). A frame analysis and a stack run exclude each other like they do in the
//! Swift app (`StackingModel.isRunning` and `AnalysisModel.isRunning` both lock the other's start); the stack queue works in the
//! background beside them and waits while one of the two runs (`StackQueueModel.isBlockedByMainStack`). One small shared value, so the
//! Analyze step (part A) and the Stack step ask the same question. No Tauri types: the commands hand the gate to whoever needs it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A job of the open project that holds the project's frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// The Analyze step measures the frames.
    Analysis,
    /// The Stack step runs the pipeline (also the masters-only and the mosaic run).
    Stack,
}

impl Job {
    /// The name the window uses ("analysis", "stack").
    pub fn name(self) -> &'static str {
        match self {
            Job::Analysis => "analysis",
            Job::Stack => "stack",
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    job: Option<Job>,
    /// The queue is working through its entries (it also is while it waits for a job to end).
    queue_working: bool,
}

/// The shared state. Cheap to clone: all clones see the same job.
#[derive(Debug, Clone, Default)]
pub struct Activity {
    inner: Arc<Mutex<Inner>>,
}

/// Holds the job for as long as it lives; dropping it frees the gate, also when the job's thread panics.
#[derive(Debug)]
#[must_use = "the job ends when the guard is dropped"]
pub struct JobGuard {
    activity: Activity,
    job: Job,
}

impl JobGuard {
    pub fn job(&self) -> Job {
        self.job
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        let mut inner = self.activity.lock();
        if inner.job == Some(self.job) {
            inner.job = None;
        }
    }
}

impl Activity {
    pub fn new() -> Activity {
        Activity::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Takes the gate for `job`; `Err` names the job that holds it, which is also the answer when the same job runs already.
    pub fn begin(&self, job: Job) -> Result<JobGuard, Job> {
        let mut inner = self.lock();
        if let Some(running) = inner.job {
            return Err(running);
        }
        inner.job = Some(job);
        Ok(JobGuard {
            activity: self.clone(),
            job,
        })
    }

    /// The job that runs now.
    pub fn current(&self) -> Option<Job> {
        self.lock().job
    }

    pub fn is_stack_running(&self) -> bool {
        self.current() == Some(Job::Stack)
    }

    pub fn is_analysis_running(&self) -> bool {
        self.current() == Some(Job::Analysis)
    }

    /// The queue's worker started or finished; the queue's own callback tells.
    pub fn set_queue_working(&self, working: bool) {
        self.lock().queue_working = working;
    }

    pub fn is_queue_working(&self) -> bool {
        self.lock().queue_working
    }

    /// Whether something runs that quitting or switching the project would cut short.
    pub fn is_anything_running(&self) -> bool {
        let inner = self.lock();
        inner.job.is_some() || inner.queue_working
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_job_is_refused_while_one_runs() {
        let activity = Activity::new();
        let guard = activity.begin(Job::Analysis).expect("the gate is free");
        assert_eq!(activity.begin(Job::Stack).unwrap_err(), Job::Analysis);
        assert_eq!(activity.begin(Job::Analysis).unwrap_err(), Job::Analysis);
        assert!(activity.is_analysis_running() && !activity.is_stack_running());
        drop(guard);
        assert!(activity.begin(Job::Stack).is_ok());
    }

    #[test]
    fn the_gate_is_freed_when_the_job_thread_panics() {
        let activity = Activity::new();
        let for_thread = activity.clone();
        let result = std::thread::spawn(move || {
            let _guard = for_thread.begin(Job::Stack).expect("free");
            panic!("the run failed hard");
        })
        .join();
        assert!(result.is_err());
        assert_eq!(activity.current(), None);
        assert!(activity.begin(Job::Stack).is_ok());
    }

    #[test]
    fn the_queue_counts_as_running_work_but_does_not_hold_the_gate() {
        let activity = Activity::new();
        assert!(!activity.is_anything_running());
        activity.set_queue_working(true);
        assert!(activity.is_anything_running() && activity.current().is_none());
        assert!(activity.begin(Job::Stack).is_ok());
        activity.set_queue_working(false);
        assert!(!activity.is_queue_working());
    }
}
