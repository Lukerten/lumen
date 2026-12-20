//! Synchronous sender for the standard desktop notification interface.

use std::collections::HashMap;

use zbus::{
    blocking::{Connection, Proxy},
    zvariant::OwnedValue,
};

use crate::{FREEDESKTOP_INTERFACE, OBJECT_PATH, SERVICE};

/// Arguments to `org.freedesktop.Notifications.Notify`.
pub struct Notification<'a> {
    pub app_name: &'a str,
    pub replaces_id: u32,
    pub app_icon: &'a str,
    pub summary: &'a str,
    pub body: &'a str,
    pub actions: &'a [&'a str],
    pub hints: &'a HashMap<String, OwnedValue>,
    pub expire_timeout: i32,
}

pub struct NotificationSender {
    connection: Connection,
}

impl NotificationSender {
    /// Connect to the session bus without requiring a notification service to be running.
    pub fn session() -> zbus::Result<Self> {
        Ok(Self::from_connection(Connection::session()?))
    }

    pub fn from_connection(connection: Connection) -> Self {
        Self { connection }
    }

    /// Send a notification and return the ID assigned by the service.
    pub fn send(&self, notification: &Notification<'_>) -> zbus::Result<u32> {
        let proxy = Proxy::new(
            &self.connection,
            SERVICE,
            OBJECT_PATH,
            FREEDESKTOP_INTERFACE,
        )?;
        let arguments = (
            notification.app_name,
            notification.replaces_id,
            notification.app_icon,
            notification.summary,
            notification.body,
            notification.actions,
            notification.hints,
            notification.expire_timeout,
        );
        proxy.call("Notify", &arguments)
    }
}
