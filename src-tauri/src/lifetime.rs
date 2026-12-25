// Some platforms pause Instant during suspend. Do not extend a temporary
// permission or an access token just because the computer was sleeping.
use std::time::{Duration, Instant, SystemTime};

#[derive(Clone, Copy)]
pub(crate) struct Started {
    monotonic: Instant,
    wall: SystemTime,
}

impl Started {
    pub fn now() -> Self {
        Self {
            monotonic: Instant::now(),
            wall: SystemTime::now(),
        }
    }
    pub fn elapsed(self) -> Duration {
        self.monotonic
            .elapsed()
            .max(self.wall.elapsed().unwrap_or_default())
    }
    #[cfg(test)]
    pub fn slept(seconds: u64) -> Self {
        Self {
            wall: SystemTime::now() - Duration::from_secs(seconds),
            ..Self::now()
        }
    }
}

pub(crate) struct Lifetime {
    start: Started,
    ttl: Duration,
}
impl Lifetime {
    pub fn new(start: Started, ttl: Duration) -> Self {
        Self { start, ttl }
    }
    pub fn expired(&self) -> bool {
        self.start.elapsed() >= self.ttl
    }
}
impl Default for Lifetime {
    fn default() -> Self {
        Self::new(Started::now(), Duration::ZERO)
    }
}

#[test]
fn suspend_and_wall_clock_rollback_do_not_extend_validity() {
    assert!(Lifetime::default().expired());
    assert!(Lifetime::new(Started::slept(301), Duration::from_secs(300)).expired());
    let reversed = Started {
        monotonic: Instant::now() - Duration::from_secs(61),
        wall: SystemTime::now() + Duration::from_secs(600),
    };
    assert!(Lifetime::new(reversed, Duration::from_secs(60)).expired());
}
