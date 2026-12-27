use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::{TaskContext, TaskOutcome};

/// The work of one request.
pub(crate) type Job<T> = Box<dyn FnOnce(&TaskContext<T>) -> TaskOutcome<T> + Send>;

/// A request waiting for a worker.
pub(crate) struct QueuedTask<T> {
    pub(crate) context: TaskContext<T>,
    pub(crate) job: Job<T>,
}

/// A fixed set of worker threads fed by one bounded task queue.
pub(crate) struct WorkerPool<T> {
    tasks: Option<SyncSender<QueuedTask<T>>>,
    workers: Vec<JoinHandle<()>>,
}

impl<T: Send + 'static> WorkerPool<T> {
    /// Starts `workers` threads sharing a queue of `queue_capacity` tasks.
    pub(crate) fn start(workers: usize, queue_capacity: usize) -> io::Result<Self> {
        let (sender, receiver) = sync_channel(queue_capacity);
        let receiver = Arc::new(Mutex::new(receiver));
        let mut pool = Self {
            tasks: Some(sender),
            workers: Vec::with_capacity(workers),
        };
        for index in 0..workers {
            let receiver = Arc::clone(&receiver);
            let spawned = thread::Builder::new()
                .name(format!("logsy-worker-{index}"))
                .spawn(move || run_worker(&receiver));
            match spawned {
                Ok(handle) => pool.workers.push(handle),
                Err(error) => {
                    // Join the threads already started rather than leaving
                    // them detached.
                    pool.shutdown();
                    return Err(error);
                }
            }
        }
        Ok(pool)
    }

    /// Queues `task` if there is room, without blocking.
    pub(crate) fn try_submit(
        &self,
        task: QueuedTask<T>,
    ) -> Result<(), TrySendError<QueuedTask<T>>> {
        match &self.tasks {
            Some(sender) => sender.try_send(task),
            None => Err(TrySendError::Disconnected(task)),
        }
    }

    /// Closes the queue and joins every worker. Workers finish the task they
    /// are running, then drain the queue; callers cancel tasks first so that
    /// draining is quick.
    pub(crate) fn shutdown(&mut self) {
        self.tasks = None;
        for worker in self.workers.drain(..) {
            // A worker thread can only panic through a bug in this module
            // (task panics are caught in `run_task`). Such a panic has already
            // been reported by the panic hook, and shutdown must still join
            // the remaining workers, so the join error is not propagated.
            let _ = worker.join();
        }
    }
}

fn run_worker<T>(tasks: &Mutex<Receiver<QueuedTask<T>>>) {
    loop {
        // The lock is held only while waiting for the next task, never while
        // running one, so a panicking task cannot poison it.
        let next = match tasks.lock() {
            Ok(receiver) => receiver.recv(),
            Err(_) => return,
        };
        match next {
            Ok(task) => run_task(task),
            // The queue is closed and empty: the pool is shutting down.
            Err(_) => return,
        }
    }
}

fn run_task<T>(task: QueuedTask<T>) {
    let QueuedTask { context, job } = task;
    let outcome = if context.is_cancelled() {
        TaskOutcome::Cancelled
    } else {
        // The job and its captures are dropped if it panics, and the context
        // only holds a token and a channel sender, so no broken state is
        // observed after unwinding.
        catch_unwind(AssertUnwindSafe(|| job(&context))).unwrap_or(TaskOutcome::Panicked)
    };
    context.finish(outcome);
}
