use crate::service::Notifications;
use dbus::OBJECT_PATH;
use tokio::sync::watch;
use zbus::{Connection, fdo, interface, object_server::SignalEmitter};

#[derive(Clone)]
pub struct RuntimeControl {
    service: Notifications,
    connection: Connection,
    runtime: tokio::runtime::Handle,
}

impl RuntimeControl {
    pub fn new(service: Notifications, connection: Connection) -> Self {
        Self {
            service,
            connection,
            runtime: tokio::runtime::Handle::current(),
        }
    }
}

#[interface(name = "org.lumen.Notifications.Control1")]
impl RuntimeControl {
    fn get_zen(&self) -> fdo::Result<bool> {
        self.service.zen()
    }

    fn get_snapshot(&self) -> fdo::Result<String> {
        self.service
            .snapshot_json(None)
            .map(|(snapshot, _)| snapshot)
    }

    fn get_live_snapshot(&self, known_history_revision: u64) -> fdo::Result<(String, u64)> {
        self.service.snapshot_json(Some(known_history_revision))
    }

    fn get_image(&self, id: u32, generation: u64) -> fdo::Result<String> {
        self.service.image(id, generation)
    }

    fn set_zen(&self, enabled: bool) -> fdo::Result<()> {
        self.service.update_zen(Some(enabled))
    }

    fn toggle_zen(&self) -> fdo::Result<()> {
        self.service.update_zen(None)
    }

    fn presented(&self, id: u32, default_timeout_ms: u32) -> fdo::Result<()> {
        let Some(deadline) = self.service.present(id, default_timeout_ms)? else {
            return Ok(());
        };
        let service = self.service.clone();
        let connection = self.connection.clone();
        self.runtime.spawn(async move {
            tokio::time::sleep_until(tokio::time::Instant::from_std(deadline.at)).await;
            match service.finish_presentation(id, deadline.generation) {
                Ok(Some(reason)) => {
                    if let Err(error) = service.emit_closed(&connection, id, reason).await {
                        crate::verbose_log(format_args!(
                            "failed to emit expiry for notification {id}: {error}"
                        ));
                    }
                }
                Ok(None) => {}
                Err(error) => crate::verbose_log(format_args!(
                    "failed to finish presentation for notification {id}: {error}"
                )),
            }
        });
        Ok(())
    }

    fn seen_in_center(&self, entries: Vec<(u32, u64)>) -> fdo::Result<()> {
        self.service.seen_in_center(entries)
    }

    async fn dismiss(&self, id: u32) -> fdo::Result<()> {
        self.dismiss_many(vec![id]).await
    }

    async fn dismiss_many(&self, ids: Vec<u32>) -> fdo::Result<()> {
        for id in self.service.dismiss(ids)? {
            self.service
                .emit_closed(&self.connection, id, notify::CloseReason::Dismissed)
                .await
                .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        }
        Ok(())
    }

    async fn clear(&self, id: u32) -> fdo::Result<()> {
        self.clear_many(vec![id]).await
    }

    async fn clear_many(&self, ids: Vec<u32>) -> fdo::Result<()> {
        for id in self.service.clear(ids)? {
            self.service
                .emit_closed(&self.connection, id, notify::CloseReason::Dismissed)
                .await
                .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        }
        Ok(())
    }

    async fn invoke_action(&self, id: u32, key: String) -> fdo::Result<()> {
        self.act(id, None, &key).await
    }

    async fn invoke_action_at(&self, id: u32, generation: u64, key: String) -> fdo::Result<()> {
        self.act(id, Some(generation), &key).await
    }

    #[zbus(signal)]
    async fn state_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

impl RuntimeControl {
    async fn act(&self, id: u32, generation: Option<u64>, key: &str) -> fdo::Result<()> {
        let outcome = self.service.invoke_action(id, generation, key)?;
        self.service
            .emit_action_invoked(&self.connection, id, key)
            .await
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        if outcome == notify::ActionOutcome::Dismissed {
            self.service
                .emit_closed(&self.connection, id, notify::CloseReason::Dismissed)
                .await
                .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        }
        Ok(())
    }
}

pub async fn broadcast_state_changes(connection: Connection, mut changes: watch::Receiver<()>) {
    let Ok(interface) = connection
        .object_server()
        .interface::<_, RuntimeControl>(OBJECT_PATH)
        .await
    else {
        return;
    };
    while changes.changed().await.is_ok() {
        if let Err(error) = RuntimeControl::state_changed(interface.signal_emitter()).await {
            crate::verbose_log(format_args!(
                "failed to broadcast notification state: {error}"
            ));
            return;
        }
    }
}
