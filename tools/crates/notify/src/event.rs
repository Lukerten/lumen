use crate::CloseReason;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotificationEvent {
    Added { id: u32 },
    Replaced { id: u32 },
    Ready { id: u32 },
    Presented { id: u32 },
    Closed { id: u32, reason: CloseReason },
    ActionInvoked { id: u32, key: String },
}
