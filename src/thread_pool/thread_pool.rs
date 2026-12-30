use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use crossbeam::queue::SegQueue;
use sal_core::{dbg::Dbg, error::Error};
use super::{job::Job, scaling::Scaling, scheduler::Scheduler, worker::Worker, JoinHandle};
///
/// ### Provides ready to execute specified number of threads.
/// - From start has only 1 or 2 prepared treads.
/// - If all prepared threads are busy, new treds will be added to pool.
/// - Number of threads limited by capacity, by default 64.
/// - If workers remain busy after the shutdown timeout expires, ThreadPool skips them and forces exit.
pub struct ThreadPool {
    workers: Arc<SegQueue<Worker>>,
    scheduler: Scheduler,
    sender: kanal::Sender<Job>,
    scaling: Arc<Scaling>,
    shutdown_timeout: Duration,
    /// Shutdoun requested
    exit: Arc<AtomicBool>,
}
//
impl ThreadPool {
    ///
    /// Returns [ThreadPool] new instance
    /// - `capacity` maximum number of threads, by default 64
    pub fn new(parent: impl AsRef<str>, capacity: Option<usize>) -> Self {
        let dbg = Dbg::new(parent, "ThreadPool");
        let exit = Arc::new(AtomicBool::new(false));
        let (sender, receiver) = kanal::bounded(16_000);
        let workers = Arc::new(SegQueue::new());
        let scaling = Scaling::new(&dbg, capacity, receiver.clone(), workers.clone(), exit.clone());
        let size = (scaling.capacity() / 4).max(1);
        log::debug!("{dbg}.new | Creating {size} new workers...");
        for _ in 0..size {
            let id = scaling.size() + 1;
            workers.push(Worker::new(
                &dbg,
                id,
                receiver.clone(),
                scaling.clone(),
            ));
        }
        ThreadPool {
            workers,
            scheduler: Scheduler::new(scaling.clone(), sender.clone()),
            sender,
            scaling,
            shutdown_timeout: Duration::from_secs(15),
            exit,
        }
    }
    ///
    /// Updates the timeout before forced exit, default 15 sec.
    ///
    /// The value is clamped to `10 ms..=24 h`.
    ///
    /// The timeout bounds each shutdown phase separately: waiting for workers to take
    /// queued tasks, and waiting for workers to exit. So the worst-case duration of
    /// [Self::shutdown] is up to `2 * timeout` (30 sec by default).
    ///
    /// If workers remain busy after the shutdown timeout expires, ThreadPool skips them and forces exit.
    pub fn with_shutdown_timeout(mut self, timeout: Duration) -> Self {
        self.shutdown_timeout = timeout
            .clamp(Duration::from_millis(10), Duration::from_hours(24));
        self
    }
    ///
    /// Maximum possible number of [Worker]'s
    pub fn capacity(&self) -> usize {
        self.scaling.capacity()
    }
    ///
    /// Current number of [Worker]'s
    pub fn size(&self) -> usize {
        self.scaling.size()
    }
    ///
    /// Current not a busy [Worker]'s
    pub fn free(&self) -> usize {
        self.scaling.free()
    }
    ///
    /// Returns [Scheduler] linked to the current [TreadPool]
    ///
    /// **Example**
    /// ```ignore
    /// let thread_pool = ThreadPool::new(&dbg, Some(1));
    /// let scheduler = thread_pool.scheduler();
    /// let result = scheduler.spawn(move || {
    ///     std::thread::sleep(Duration::from_millis(load));
    ///     result.fetch_add(1, Ordering::AcqRel);
    /// }).unwrap();
    /// assert!(result.join().unwrap() == ());
    /// thread_pool.join().unwrap();
    /// ```
    pub fn scheduler(&self) -> Scheduler {
        Scheduler::new(self.scaling.clone(), self.sender.clone())
    }
    ///
    /// Spawns a new task to be scheduled on the [ThreadPool]
    pub fn spawn<F, T>(&self, f: F) -> Result<JoinHandle<T>, Error>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        self.scheduler.spawn(f)
    }
    ///
    /// Spawns a named new task to be scheduled on the [ThreadPool]
    pub fn spawn_named<F, T>(&self, name: impl Into<String> ,f: F) -> Result<JoinHandle<T>, Error>
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static,
    {
        self.scheduler.spawn_named(name, f)
    }
    ///
    /// Returns all workers from self.workers
    fn send_exit_workers(&self) -> Vec<Worker> {
        if self.workers.is_empty() {
            return vec![];
        }
        let mut workers = Vec::with_capacity(self.workers.len());
        while !self.workers.is_empty() {
            match self.workers.pop() {
                Some(worker) => {
                    workers.push(worker);
                }
                None => break,
            }
        }
        workers
    }
    ///
    /// Sends `Shutdown` signal to all scheduled tasks and join them.
    /// This means all tasks will finish current jobs and then exit.
    ///
    /// Equivalent to [Self::shutdown]: returns `Err` if any worker did not finish
    /// before the shutdown timeout expires.
    pub fn join(&self) -> Result<(), Error> {
        self.shutdown()
    }
    ///
    /// ### Places a shutdown signal for all workers and gracefully waits for them to finish.
    ///
    /// Existing scheduled tasks will be processed before workers exit.
    ///
    /// The wait is bounded by the shutdown timeout (see [Self::with_shutdown_timeout],
    /// default 15 sec): first the pool waits for workers to take all queued tasks from
    /// the channel, then the channel is closed and the pool waits for workers to exit.
    ///
    /// > **If workers remain busy after the shutdown timeout expires, ThreadPool skips them and forces exit.**
    ///
    /// **On timeout:**
    /// - tasks still in the queue are discarded, and their [JoinHandle]s return `Err`;
    /// - busy workers are detached: their threads keep running until the current task returns;
    /// - returns `Err` listing the workers that did not finish in time.
    ///
    /// > **Важно! Опасность дедлока при Graceful Shutdown:**
    /// В ThreadPool очередь задач инициализируется как `kanal::bounded(16_000)`.
    /// Если пользователь закинет 16 000 задач и сразу вызовет `shutdown()` (или объект выйдет из скоупа и сработает Drop),
    /// очередь будет заполнена под завязку. Добавление новой задачи и постановка ее в очередь это блокирующая операция.
    /// Главный поток зависнет ожидая, пока воркеры разгребут очередь и освободят место для сигнала `Shutdown`.
    ///
    /// > **Dead Lock**: Если задачи в очереди завязаны на ожидании чего-либо от главного потока (который сейчас заблокирован),
    /// произойдет глухой дедлок.
    pub fn shutdown(&self) -> Result<(), Error> {
        let error = Error::new("ThreadPool", "shutdown");
        self.exit.store(true, Ordering::Release);
        // Даем воркерам время забрать все задачи из канала
        let deadline = Instant::now() + self.shutdown_timeout;
        while !self.sender.is_empty() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        if !self.sender.is_empty() {
            log::warn!("ThreadPool.shutdown | Shutdown timed out after {:?}, forcing termination...", self.shutdown_timeout);
        }
        if let Err(err) = self.sender.close() {
            log::debug!("ThreadPool.shutdown | Channel close error: {:?}", err);
        }
        let deadline = Instant::now() + self.shutdown_timeout;
        let mut errors = vec![];
        let mut remaining_workers = self.send_exit_workers();
        log::trace!("ThreadPool.shutdown | Shutdown signal sent to {} workers", remaining_workers.len());
        while !remaining_workers.is_empty() {
            if let Some(worker) = remaining_workers.pop() {
                while !worker.is_closed() && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(1));
                }
                if worker.is_closed() {
                    if let Err(err) = worker.join() {
                        let err = error.pass(format!("{:?}", err));
                        log::warn!("{}", err);
                        errors.push(err);
                    }
                } else {
                    log::warn!("ThreadPool.shutdown | Worker {} of {} is still busy", worker.id(), remaining_workers.len() + 1);
                    errors.push(error.pass(format!("Worker {} did not finish before timeout", worker.id())));
                }
            }
            if !self.workers.is_empty() {
                remaining_workers.extend(self.send_exit_workers());
            }
        }
        if !errors.is_empty() {
            return Err(error.err(
                errors.iter().fold(String::new(), |acc, err| {
                    format!("{}\n{:?}", acc, err)
                })
            ));
        }
        Ok(())
    }
}
//
impl Drop for ThreadPool {
    /// Calls [ThreadPool::shutdown], ignoring its result.
    ///
    /// Can block the dropping thread for up to `2 * shutdown_timeout` (30 sec by default).
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}
