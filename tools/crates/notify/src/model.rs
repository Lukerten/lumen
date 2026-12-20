use crate::{Deadline, NotificationInput, input::render_body};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    Critical,
}

impl Urgency {
    pub fn from_hint(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Low),
            1 => Some(Self::Normal),
            2 => Some(Self::Critical),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lifecycle {
    Held,
    Ready,
    Presented,
    Retained,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    ClosedByCall = 3,
    Undefined = 4,
}

#[derive(Clone, Debug)]
pub struct Notification {
    pub id: u32,
    pub received_at_ms: u64,
    pub sender: String,
    pub input: NotificationInput,
    pub lifecycle: Lifecycle,
    pub deadline: Option<Deadline>,
    pub generation: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSnapshot {
    pub id: u32,
    pub generation: String,
    pub received_at_ms: u64,
    pub app_name: String,
    pub app_icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<crate::Action>,
    pub urgency: Urgency,
    pub expire_timeout: i32,
    pub image: Option<crate::ImageData>,
    pub hints: std::collections::BTreeMap<String, String>,
    pub lifecycle: Lifecycle,
}

impl From<&Notification> for NotificationSnapshot {
    fn from(notification: &Notification) -> Self {
        Self {
            id: notification.id,
            generation: notification.generation.to_string(),
            received_at_ms: notification.received_at_ms,
            app_name: notification.input.app_name.clone(),
            app_icon: notification.input.app_icon.clone(),
            summary: notification.input.summary.clone(),
            body: render_body(&notification.input.body),
            actions: notification.input.actions.clone(),
            urgency: notification.input.urgency,
            expire_timeout: notification.input.expire_timeout,
            image: notification.input.image.clone(),
            hints: notification.input.hints.clone(),
            lifecycle: notification.lifecycle,
        }
    }
}
