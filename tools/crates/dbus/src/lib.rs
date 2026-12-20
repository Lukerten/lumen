//! D-Bus clients for the desktop notification service and Lumen's control extension.

pub mod control;
pub mod freedesktop;

pub const SERVICE: &str = "org.freedesktop.Notifications";
pub const OBJECT_PATH: &str = "/org/freedesktop/Notifications";
pub const FREEDESKTOP_INTERFACE: &str = "org.freedesktop.Notifications";
pub const CONTROL_INTERFACE: &str = "org.lumen.Notifications.Control1";
