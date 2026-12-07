use std::sync::{Arc, Mutex, mpsc};
use std::thread;

/// An accepted job keeps its slot until the consumer receives the result.
/// This bounds queued requests, running jobs and unconsumed results together.
pub(crate) struct Workers<J, R> {
    input: Option<mpsc::SyncSender<J>>,
    results: mpsc::Receiver<R>,
    threads: Vec<thread::JoinHandle<()>>,
    capacity: usize,
    outstanding: usize,
}

impl<J: Send + 'static, R: Send + 'static> Workers<J, R> {
    pub(crate) fn new(count: usize, run: fn(J) -> R) -> Self {
        assert!(count > 0);
        let capacity = count * 2;
        let (tx, rx) = mpsc::sync_channel::<J>(capacity);
        let (done, results) = mpsc::channel();
        let receiver = Arc::new(Mutex::new(rx));
        let mut threads = Vec::with_capacity(count);
        for index in 0..count {
            let source = receiver.clone();
            let done = done.clone();
            threads.push(
                thread::Builder::new()
                    .name(format!("terrain-{index}"))
                    .spawn(move || {
                        loop {
                            let job = source.lock().unwrap().recv();
                            let Ok(job) = job else { break };
                            if done.send(run(job)).is_err() {
                                break;
                            }
                        }
                    })
                    .expect("create terrain worker"),
            );
        }
        Self {
            input: Some(tx),
            results,
            threads,
            capacity,
            outstanding: 0,
        }
    }

    pub(crate) fn available(&self) -> bool {
        self.outstanding < self.capacity
    }
    pub(crate) fn outstanding(&self) -> usize {
        self.outstanding
    }

    pub(crate) fn submit(&mut self, job: J) {
        assert!(self.available());
        self.input
            .as_ref()
            .unwrap()
            .try_send(job)
            .unwrap_or_else(|_| panic!("terrain worker stopped"));
        self.outstanding += 1;
    }

    pub(crate) fn poll(&mut self) -> Option<R> {
        let result = self.results.try_recv().ok()?;
        self.outstanding -= 1;
        Some(result)
    }
}

impl<J, R> Drop for Workers<J, R> {
    fn drop(&mut self) {
        self.input.take();
        for worker in self.threads.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completed_jobs_keep_their_slots_until_consumed() {
        let mut pool = Workers::new(1, |x: usize| x + 1);
        pool.submit(3);
        pool.submit(7);
        assert!(!pool.available());
        let mut values = vec![];
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while values.len() < 2 {
            if let Some(value) = pool.poll() {
                values.push(value);
            }
            assert!(std::time::Instant::now() < deadline);
            thread::yield_now();
        }
        assert_eq!(values, [4, 8]);
        assert!(pool.available());
        assert_eq!(pool.outstanding(), 0);
    }
}
