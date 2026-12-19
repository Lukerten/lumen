use std::time::{Duration, Instant};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    pub at: Instant,
    pub generation: u64,
}

pub(crate) fn for_timeout(timeout_ms: i32, now: Instant, generation: u64) -> Option<Deadline> {
    let duration = match timeout_ms {
        -1 => DEFAULT_TIMEOUT,
        0 => return None,
        milliseconds => Duration::from_millis(milliseconds as u64),
    };
    Some(Deadline {
        at: now + duration,
        generation,
    })
}
