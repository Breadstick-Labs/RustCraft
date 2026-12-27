//! Decode off the frame thread. Fast saves coalesce to one queued request.
//! The current generation stays visible until the newest edit is complete.
use std::thread::{Builder, JoinHandle};

type Job<T> = Box<dyn FnOnce() -> Result<T, String> + Send>;

pub(crate) struct Refresh<T> {
    active: Option<JoinHandle<Result<T, String>>>,
    queued: Option<Job<T>>,
    obsolete: bool,
}

impl<T> Default for Refresh<T> {
    fn default() -> Self {
        Self {
            active: None,
            queued: None,
            obsolete: false,
        }
    }
}

impl<T: Send + 'static> Refresh<T> {
    pub(crate) fn start(
        &mut self,
        job: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<(), String> {
        if self.active.is_some() {
            self.queued = Some(Box::new(job));
        } else {
            self.active = Some(
                Builder::new()
                    .name("mob repaint".into())
                    .spawn(job)
                    .map_err(|err| err.to_string())?,
            );
            self.obsolete = false;
        }
        Ok(())
    }

    /// Reselecting the published look supersedes any in-flight request.
    #[cfg(any(test, feature = "item-studio"))]
    pub(crate) fn cancel(&mut self) {
        self.queued = None;
        self.obsolete = true;
    }

    pub(crate) fn pending(&self) -> bool {
        self.active.is_some()
    }

    /// Only called from the frame boundary. Joining a finished job never
    /// waits on the artist's disk or PNG decoder.
    pub(crate) fn poll(&mut self) -> Option<Result<T, String>> {
        if !self.active.as_ref()?.is_finished() {
            return None;
        }
        let result = self
            .active
            .take()?
            .join()
            .unwrap_or_else(|_| Err("Could not finish loading mob art".into()));
        if let Some(next) = self.queued.take() {
            // Release any prepared icon pages before starting their replacement.
            drop(result);
            return self.start(next).err().map(Err);
        }
        if self.obsolete {
            return None;
        }
        Some(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(loader: &mut Refresh<T>) -> Option<Result<T, String>> {
        let until = Instant::now() + Duration::from_secs(10);
        while loader.pending() {
            if let Some(result) = loader.poll() {
                return Some(result);
            }
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        None
    }

    #[test]
    fn superseded_loads_cannot_replace_a_newer_edit_or_rollback_a_look() {
        let mut queue = Refresh::default();
        let (go, hold) = std::sync::mpsc::channel();
        queue
            .start(move || {
                hold.recv().unwrap();
                Err("old image".to_owned())
            })
            .unwrap();
        queue.start(|| panic!("discarded edit")).unwrap();
        queue.start(|| Ok(17)).unwrap();
        assert!(queue.poll().is_none());
        go.send(()).unwrap();
        assert_eq!(wait(&mut queue), Some(Ok(17)));
        queue.start(|| Ok(18)).unwrap();
        queue.cancel();
        assert_eq!(wait(&mut queue), None);
        queue.start(|| Err("bad pixel".to_owned())).unwrap();
        assert_eq!(wait(&mut queue), Some(Err("bad pixel".to_owned())));
    }

    #[test]
    fn a_queued_repaint_starts_after_the_previous_resources_are_released() {
        use std::sync::Arc;
        let mut queue = Refresh::default();
        let stale = Arc::new(42);
        let weak = Arc::downgrade(&stale);
        queue.start(move || Ok(stale)).unwrap();
        for _ in 0..32 {
            queue.start(|| panic!("obsolete request ran")).unwrap();
        }
        queue
            .start(move || {
                assert!(weak.upgrade().is_none());
                Ok(Arc::new(7))
            })
            .unwrap();
        assert_eq!(wait(&mut queue), Some(Ok(Arc::new(7))));
        assert!(!queue.pending());
    }
}
