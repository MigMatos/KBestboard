//! Bounded handoff and deadline policy shared by the software and USB workers.
use std::sync::{
    Condvar, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

pub struct Latest<T> {
    slot: Mutex<Option<T>>,
    wake: Condvar,
    replaced: AtomicU64,
}
impl<T> Default for Latest<T> {
    fn default() -> Self {
        Self {
            slot: Mutex::new(None),
            wake: Condvar::new(),
            replaced: AtomicU64::new(0),
        }
    }
}
impl<T> Latest<T> {
    pub fn put(&self, value: T) {
        if self.slot.lock().unwrap().replace(value).is_some() {
            self.replaced.fetch_add(1, Ordering::Relaxed);
        }
        self.wake.notify_one();
    }
    pub fn take(&self) -> Option<T> {
        self.slot.lock().unwrap().take()
    }
    pub fn wait(&self, timeout: Duration) {
        let slot = self.slot.lock().unwrap();
        if slot.is_none() {
            drop(self.wake.wait_timeout(slot, timeout).unwrap());
        }
    }
    pub fn notify(&self) {
        self.wake.notify_all();
    }
    pub fn replaced(&self) -> u64 {
        self.replaced.load(Ordering::Relaxed)
    }
}

pub fn next_deadline(previous: Instant, period: Duration, now: Instant) -> Instant {
    let next = previous + period;
    if next <= now { now + period } else { next }
}

#[derive(Default)]
pub struct Retry {
    failures: usize,
}
impl Retry {
    pub fn next_delay(&mut self) -> Option<Duration> {
        let delay = [500, 1000, 2000].get(self.failures).copied()?;
        self.failures += 1;
        Some(Duration::from_millis(delay))
    }
    pub fn reset(&mut self) {
        self.failures = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_frame_wins_without_a_backlog() {
        let q = Latest::default();
        for n in 0..1000 {
            q.put(n);
        }
        assert_eq!(q.take(), Some(999));
        assert_eq!(q.take(), None);
        assert_eq!(q.replaced(), 999);
    }
    #[test]
    fn missed_deadlines_never_generate_catchup_bursts() {
        let now = Instant::now();
        let period = Duration::from_millis(67);
        assert_eq!(next_deadline(now, period, now), now + period);
        assert_eq!(
            next_deadline(now, period, now + period * 20),
            now + period * 21
        );
    }
    #[test]
    fn retry_budget_is_bounded_and_can_be_reset_after_recovery() {
        let mut r = Retry::default();
        assert_eq!(r.next_delay(), Some(Duration::from_millis(500)));
        assert_eq!(r.next_delay(), Some(Duration::from_secs(1)));
        assert_eq!(r.next_delay(), Some(Duration::from_secs(2)));
        assert_eq!(r.next_delay(), None);
        r.reset();
        assert!(r.next_delay().is_some());
    }
}
