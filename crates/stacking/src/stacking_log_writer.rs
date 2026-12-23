//! Swift: `StackingLogWriter`. Writes a [`StackingLog`] to the project's `logs` folder while the run goes on, not only when it is
//! over (SIDEREA-104): the file exists from the start and is rewritten whenever the run reports something (a step starts or ends, a
//! frame is skipped, a frame is aligned), so a crash or a hang leaves the log up to the last event, marked as "Run in progress".
//! [`StackingLogWriter::flush`] writes the final text once the log is concluded.
//!
//! Events arrive from any thread; the writes happen on a worker thread of their own, never on the caller's. A burst of events
//! costs one write: while a write is queued, further events only keep it pending, and it renders the log when it runs.
//! Swift's `flush()` is `async`; here it blocks until the worker is through (the pipeline is synchronous code).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;

use crate::project_logs::ProjectLogs;
use crate::stacking_log::StackingLog;
use crate::step::StackingEvent;
use crate::time::Moment;

enum Message {
    /// Write the log as it stands.
    Write,
    /// Write the log as it stands, then say so.
    Flush(Sender<()>),
}

pub struct StackingLogWriter {
    /// The log file; it is replaced by every write.
    url: PathBuf,
    log: Arc<StackingLog>,
    sender: Option<Sender<Message>>,
    worker: Option<JoinHandle<()>>,
    /// Whether a write is queued and has not started yet.
    queued: Arc<AtomicBool>,
}

impl StackingLogWriter {
    /// Takes the file name for a run started at `date` and writes the log as it stands. Fails if the folder cannot be created.
    pub fn new(
        log: Arc<StackingLog>,
        logs: ProjectLogs,
        date: Moment,
    ) -> std::io::Result<StackingLogWriter> {
        let url = logs.reserve(date)?;
        logs.replace(&url, &log.render())?;
        let (sender, receiver) = channel();
        let queued = Arc::new(AtomicBool::new(false));
        let worker = {
            let (log, url, queued) = (Arc::clone(&log), url.clone(), Arc::clone(&queued));
            std::thread::Builder::new()
                .name("siderea-log-writer".to_string())
                .spawn(move || Self::work(&receiver, &log, &logs, &url, &queued))?
        };
        Ok(StackingLogWriter {
            url,
            log,
            sender: Some(sender),
            worker: Some(worker),
            queued,
        })
    }

    /// The log file.
    pub fn url(&self) -> &std::path::Path {
        &self.url
    }

    /// Forwards the event to the log and schedules a write for everything except progress, which comes by the hundreds and says
    /// nothing the file would show.
    pub fn record(&self, event: &StackingEvent) {
        self.log.record(event);
        if matches!(event, StackingEvent::Progress { .. }) {
            return;
        }
        self.schedule();
    }

    /// Writes the log as it stands, once the queued write (if any) is done. Call it after `StackingLog::conclude` for the final text.
    pub fn flush(&self) {
        let Some(sender) = &self.sender else { return };
        let (done, wait) = channel();
        if sender.send(Message::Flush(done)).is_ok() {
            let _ = wait.recv();
        }
    }

    fn schedule(&self) {
        if self.queued.swap(true, Ordering::AcqRel) {
            return;
        }
        if let Some(sender) = &self.sender
            && sender.send(Message::Write).is_err()
        {
            self.queued.store(false, Ordering::Release);
        }
    }

    fn work(
        receiver: &Receiver<Message>,
        log: &StackingLog,
        logs: &ProjectLogs,
        url: &std::path::Path,
        queued: &AtomicBool,
    ) {
        // A log that cannot be written is not worth failing the run for.
        let write = || {
            let _ = logs.replace(url, &log.render());
        };
        while let Ok(message) = receiver.recv() {
            queued.store(false, Ordering::Release);
            write();
            if let Message::Flush(done) = message {
                let _ = done.send(());
            }
        }
    }
}

impl Drop for StackingLogWriter {
    fn drop(&mut self) {
        // Closing the channel ends the worker once it has written what was queued.
        self.sender = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
