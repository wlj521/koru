use std::sync::{Mutex, MutexGuard};

/// Extension trait for `Mutex` that recovers from poisoned state instead of panicking.
pub trait SafeLock<T> {
    fn safe_lock(&self) -> MutexGuard<'_, T>;
}

impl<T> SafeLock<T> for Mutex<T> {
    fn safe_lock(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned| {
            log::warn!("[mutex] recovering from poisoned state");
            poisoned.into_inner()
        })
    }
}
