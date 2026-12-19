use crate::Urgency;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    pub at: Instant,
    pub generation: u64,
}

pub(crate) fn for_timeout(
    timeout_ms: i32,
    urgency: Urgency,
    default_timeout_ms: u32,
    now: Instant,
    generation: u64,
) -> Option<Deadline> {
    if urgency == Urgency::Critical {
        return None;
    }

    let duration = match timeout_ms {
        -1 if default_timeout_ms == 0 => return None,
        -1 => Duration::from_millis(default_timeout_ms.into()),
        0 => return None,
        milliseconds => Duration::from_millis(milliseconds as u64),
    };
    Some(Deadline {
        at: now + duration,
        generation,
    })
}
