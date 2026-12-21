//! Asynchronous client for Lumen's notification control interface.

use futures_util::{FutureExt, StreamExt, select_biased};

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
    /// Fetch live state, including history only when its revision differs.
    fn get_live_snapshot(&self, known_history_revision: u64) -> zbus::Result<(String, u64)>;
    fn get_image(&self, id: u32, generation: u64) -> zbus::Result<String>;

    fn presented(&self, id: u32, default_timeout_ms: u32) -> zbus::Result<()>;
    fn seen_in_center(&self, entries: &[(u32, u64)]) -> zbus::Result<()>;
    fn dismiss(&self, id: u32) -> zbus::Result<()>;
    fn dismiss_many(&self, ids: &[u32]) -> zbus::Result<()>;
    fn clear(&self, id: u32) -> zbus::Result<()>;
    fn clear_many(&self, ids: &[u32]) -> zbus::Result<()>;
    fn invoke_action(&self, id: u32, key: &str) -> zbus::Result<()>;
    fn invoke_action_at(&self, id: u32, generation: u64, key: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    fn state_changed(&self) -> zbus::Result<()>;
}

impl ControlProxy<'_> {
    /// Subscribe before fetching state. Each owner change invalidates all local state.
    pub async fn watch_updates(
        &self,
        mut update: impl AsyncFnMut(bool) -> zbus::Result<()>,
    ) -> zbus::Result<()> {
        let mut owners = self.inner().receive_owner_changed().await?;
        let mut changes = self.receive_state_changed().await?;
        let mut connected = true;
        update(connected).await?;
        loop {
            select_biased! {
                owner = owners.next().fuse() => {
                    let Some(owner) = owner else { break };
                    if connected {
                        update(false).await?;
                    }
                    connected = owner.is_some();
                    if connected {
                        update(true).await?;
                    }
                },
                change = changes.next().fuse() => {
                    if change.is_none() {
                        break;
                    }
                    if connected {
                        update(true).await?;
                    }
                },
            }
        }
        Ok(())
    }
}
