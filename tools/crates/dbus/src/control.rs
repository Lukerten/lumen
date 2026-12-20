//! Asynchronous client for Lumen's notification control interface.

use futures_util::StreamExt;

#[zbus::proxy(
    interface = "org.lumen.Notifications.Control1",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications",
    gen_blocking = false
)]
pub trait Control {
    fn get_zen(&self) -> zbus::Result<bool>;
    fn set_zen(&self, enabled: bool) -> zbus::Result<()>;
    fn toggle_zen(&self) -> zbus::Result<()>;

    /// Fetch the current snapshot as opaque JSON text.
    fn get_snapshot(&self) -> zbus::Result<String>;

    fn presented(&self, id: u32, default_timeout_ms: u32) -> zbus::Result<()>;
    fn seen_in_center(&self, entries: &[(u32, u64)]) -> zbus::Result<()>;
    fn dismiss(&self, id: u32) -> zbus::Result<()>;
    fn dismiss_many(&self, ids: &[u32]) -> zbus::Result<()>;
    fn clear(&self, id: u32) -> zbus::Result<()>;
    fn clear_many(&self, ids: &[u32]) -> zbus::Result<()>;
    fn invoke_action(&self, id: u32, key: &str) -> zbus::Result<()>;

    /// Subscribe before fetching the initial snapshot to avoid missing intervening changes.
    #[zbus(signal)]
    fn state_changed(&self, snapshot: String) -> zbus::Result<()>;
}

impl ControlProxy<'_> {
    /// Subscribe before fetching the initial snapshot, then forward later updates.
    pub async fn watch_snapshots(&self, mut on_snapshot: impl FnMut(&str)) -> zbus::Result<()> {
        let mut changes = self.receive_state_changed().await?;
        on_snapshot(&self.get_snapshot().await?);
        while let Some(message) = changes.next().await {
            on_snapshot(&message.args()?.snapshot);
        }
        Ok(())
    }
}
