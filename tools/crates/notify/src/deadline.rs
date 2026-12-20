use crate::Urgency;
use std::time::{Duration, Instant};

const PERSISTENT_POPUP_DURATION: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PresentationEnd {
    Expire,
    Retain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    pub at: Instant,
    pub generation: u64,
    pub(crate) end: PresentationEnd,
}

pub(crate) fn for_presentation(
    timeout_ms: i32,
    urgency: Urgency,
    default_timeout_ms: u32,
    now: Instant,
    generation: u64,
) -> Deadline {
    let timeout_ms = match timeout_ms {
        -1 => default_timeout_ms as u64,
        milliseconds => milliseconds as u64,
    };
    let (duration, end) = if urgency == Urgency::Critical || timeout_ms == 0 {
        (PERSISTENT_POPUP_DURATION, PresentationEnd::Retain)
    } else {
        (Duration::from_millis(timeout_ms), PresentationEnd::Expire)
    };
    Deadline {
        at: now + duration,
        generation,
        end,
    }
}
