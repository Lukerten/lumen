use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use dbus::OBJECT_PATH;
use notify::{
    Action, ActionOutcome, CloseReason, Lifecycle, NotificationInput, NotificationSnapshot,
    NotificationStore, Urgency, validate_image,
};
use serde::Serialize;
use tokio::sync::watch;
use zbus::{fdo, interface, message::Header, object_server::SignalEmitter, zvariant::OwnedValue};

const MAX_HINT_COUNT: usize = 64;

#[derive(Serialize)]
struct Snapshot {
    #[serde(rename = "type")]
    kind: &'static str,
    zen: bool,
    notifications: Vec<NotificationSnapshot>,
    held: Vec<NotificationSnapshot>,
    retained: Vec<NotificationSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    history: Option<VecDeque<NotificationSnapshot>>,
}

impl Snapshot {
    fn new(store: &NotificationStore, include_history: bool) -> Self {
        let mut snapshot = Self {
            kind: "snapshot",
            zen: store.zen(),
            notifications: store.popup_snapshot(),
            held: Vec::new(),
            retained: Vec::new(),
            history: include_history.then(|| store.history_snapshot().clone()),
        };
        for item in store.active() {
            match item.lifecycle {
                Lifecycle::Held => snapshot.held.push(item.into()),
                Lifecycle::Retained => snapshot.retained.push(item.into()),
                Lifecycle::Ready | Lifecycle::Presented => {}
            }
        }
        snapshot
    }
}

#[derive(Clone)]
pub struct Notifications {
    store: Arc<Mutex<NotificationStore>>,
    config_path: PathBuf,
    changed: watch::Sender<()>,
}

impl Notifications {
    pub fn new(config_path: PathBuf) -> std::io::Result<Self> {
        let config = notify::NotificationConfig::load(&config_path)?;
        // Shell commands in flight from an earlier daemon must not match newly reused IDs.
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        let mut store = NotificationStore::with_generation_seed(seed);
        store.set_zen(config.zen());
        let (changed, _) = watch::channel(());
        Ok(Self {
            store: Arc::new(Mutex::new(store)),
            config_path,
            changed,
        })
    }

    #[cfg(test)]
    pub fn notification(&self, id: u32) -> Option<notify::Notification> {
        self.store.lock().ok()?.get(id).cloned()
    }

    pub fn zen(&self) -> fdo::Result<bool> {
        Ok(self.lock()?.zen())
    }

    pub fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub fn snapshot_json(&self, known_history_revision: Option<u64>) -> fdo::Result<(String, u64)> {
        let store = self.lock()?;
        let revision = store.history_revision();
        let snapshot = Snapshot::new(&store, known_history_revision != Some(revision));
        drop(store);
        let json = serde_json::to_string(&snapshot)
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        Ok((json, revision))
    }

    pub fn image(&self, id: u32, generation: u64) -> fdo::Result<String> {
        let image = self
            .lock()?
            .get(id)
            .filter(|item| item.generation == generation)
            .and_then(|item| item.input.image.clone());
        match image {
            Some(image) => image
                .data_uri()
                .map_err(|error| fdo::Error::Failed(error.to_string())),
            None => Ok(String::new()),
        }
    }

    pub fn update_zen(&self, enabled: Option<bool>) -> fdo::Result<()> {
        let mut store = self.lock()?;
        let zen = enabled.unwrap_or_else(|| !store.zen());
        let mut config = notify::NotificationConfig::load(&self.config_path)
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;
        config.set_zen(zen);
        config
            .save(&self.config_path)
            .map_err(|error| fdo::Error::Failed(error.to_string()))?;

        let ready = store.set_zen(zen);
        drop(store);
        if ready.is_empty() {
            crate::verbose_log(format_args!(
                "zen mode {}",
                if zen { "enabled" } else { "disabled" }
            ));
        } else {
            crate::verbose_log(format_args!(
                "zen mode disabled; released {} notification(s)",
                ready.len()
            ));
        }
        self.publish_change();
        Ok(())
    }

    pub fn present(
        &self,
        id: u32,
        default_timeout_ms: u32,
    ) -> fdo::Result<Option<notify::Deadline>> {
        let mut store = self.lock()?;
        if store.get(id).is_some_and(|notification| {
            matches!(
                notification.lifecycle,
                notify::Lifecycle::Presented | notify::Lifecycle::Retained
            )
        }) {
            return Ok(None);
        }
        let (deadline, _) = store
            .presented(id, Instant::now(), default_timeout_ms)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("notification {id} is not ready")))?;
        drop(store);
        self.publish_change();
        Ok(Some(deadline))
    }

    pub fn finish_presentation(
        &self,
        id: u32,
        generation: u64,
    ) -> fdo::Result<Option<CloseReason>> {
        let event = self
            .lock()?
            .finish_presentation(id, generation, Instant::now());
        if event.is_some() {
            self.publish_change();
        }
        match event {
            Some(notify::NotificationEvent::Closed { reason, .. }) => Ok(Some(reason)),
            _ => Ok(None),
        }
    }

    pub fn seen_in_center(&self, entries: Vec<(u32, u64)>) -> fdo::Result<()> {
        let mut store = self.lock()?;
        let mut changed = false;
        for (id, generation) in entries {
            changed |= store.seen_in_center(id, generation);
        }
        drop(store);
        if changed {
            self.publish_change();
        }
        Ok(())
    }

    pub fn dismiss(&self, ids: Vec<u32>) -> fdo::Result<Vec<u32>> {
        let mut store = self.lock()?;
        let removed = ids
            .into_iter()
            .filter(|&id| store.dismiss(id).is_some())
            .collect::<Vec<_>>();
        if !removed.is_empty() {
            self.publish_change();
        }
        Ok(removed)
    }

    pub fn clear(&self, ids: Vec<u32>) -> fdo::Result<Vec<u32>> {
        let mut store = self.lock()?;
        let mut changed = false;
        let removed = ids
            .into_iter()
            .filter(|&id| {
                let active = store.close(id, CloseReason::Dismissed).is_some();
                let archived = store.clear_history(id);
                changed |= active || archived;
                active
            })
            .collect::<Vec<_>>();
        if changed {
            self.publish_change();
        }
        Ok(removed)
    }

    pub fn invoke_action(
        &self,
        id: u32,
        generation: Option<u64>,
        key: &str,
    ) -> fdo::Result<ActionOutcome> {
        let outcome = self
            .lock()?
            .invoke_action(id, generation, key)
            .ok_or_else(|| {
                fdo::Error::InvalidArgs(format!(
                    "stale notification or unknown action {key:?} for {id}"
                ))
            })?;
        if outcome == ActionOutcome::Dismissed {
            self.publish_change();
        }
        Ok(outcome)
    }

    pub async fn emit_closed(
        &self,
        connection: &zbus::Connection,
        id: u32,
        reason: CloseReason,
    ) -> zbus::Result<()> {
        let interface = connection
            .object_server()
            .interface::<_, Self>(OBJECT_PATH)
            .await?;
        let emitter = interface.signal_emitter();
        Self::notification_closed(emitter, id, reason as u32).await
    }

    pub async fn emit_action_invoked(
        &self,
        connection: &zbus::Connection,
        id: u32,
        key: &str,
    ) -> zbus::Result<()> {
        let interface = connection
            .object_server()
            .interface::<_, Self>(OBJECT_PATH)
            .await?;
        let emitter = interface.signal_emitter();
        Self::action_invoked(emitter, id, key).await
    }

    fn publish_change(&self) {
        self.changed.send_replace(());
    }
}

#[interface(name = "org.freedesktop.Notifications")]
impl Notifications {
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        mut hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<u32> {
        if hints.len() > MAX_HINT_COUNT {
            return Err(fdo::Error::InvalidArgs(
                "too many notification hints".into(),
            ));
        }
        if !actions.len().is_multiple_of(2) {
            return Err(fdo::Error::InvalidArgs(
                "actions must contain key/label pairs".into(),
            ));
        }
        let (action_pairs, _) = actions.as_chunks::<2>();
        let actions = action_pairs
            .iter()
            .map(|[key, label]| Action {
                key: key.clone(),
                label: label.clone(),
            })
            .collect();
        let urgency = parse_urgency(&hints)?;
        validate_boolean_hints(&hints)?;
        let resident = parse_boolean_hint(&hints, "resident")?;
        let activation_token = parse_string_hint(&hints, "activation-token")?;
        let image = parse_image_hint(&mut hints)?;
        let normalized_hints = parse_string_hints(&hints)?;
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::InvalidArgs("missing sender".into()))?
            .to_string();
        let app_name_for_log = app_name.clone();
        let urgency_for_log = urgency;
        let (id, event) = self
            .lock()?
            .notify(
                sender,
                replaces_id,
                NotificationInput {
                    app_name,
                    app_icon,
                    summary,
                    body,
                    actions,
                    urgency,
                    resident,
                    expire_timeout,
                    image,
                    hints: normalized_hints,
                    activation_token,
                },
            )
            .map_err(|error| fdo::Error::InvalidArgs(error.to_string()))?;
        self.publish_change();
        crate::verbose_log(format_args!(
            "notification {event:?} id={id} app={app_name_for_log:?} urgency={urgency_for_log:?}"
        ));
        Ok(id)
    }

    async fn close_notification(
        &self,
        id: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::InvalidArgs("missing sender".into()))?;
        let transition =
            self.lock()?
                .close_for_sender(id, sender.as_str(), CloseReason::ClosedByCall);
        if let Some((_notification, event)) = transition {
            self.publish_change();
            crate::verbose_log(format_args!("notification closed id={id} reason={event:?}"));
            Self::notification_closed(&emitter, id, close_event_reason(&event)).await?;
        }
        Ok(())
    }

    fn get_capabilities(&self) -> Vec<String> {
        vec!["actions".into(), "body".into(), "body-markup".into()]
    }
    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "Lumen notifyd".into(),
            "Lumen".into(),
            env!("CARGO_PKG_VERSION").into(),
            "1.2".into(),
        )
    }

    #[zbus(signal)]
    async fn notification_closed(
        emitter: &SignalEmitter<'_>,
        id: u32,
        reason: u32,
    ) -> zbus::Result<()>;
    #[zbus(signal)]
    async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}

fn parse_urgency(hints: &HashMap<String, OwnedValue>) -> fdo::Result<Urgency> {
    let Some(value) = hints.get("urgency") else {
        return Ok(Urgency::default());
    };
    let value = u8::try_from(value).map_err(|_| invalid_hint("urgency must be a byte"))?;
    Urgency::from_hint(value).ok_or_else(|| invalid_hint("urgency must be 0, 1, or 2"))
}

fn parse_string_hint(
    hints: &HashMap<String, OwnedValue>,
    name: &str,
) -> fdo::Result<Option<String>> {
    hints
        .get(name)
        .map(|value| {
            String::try_from(value.clone())
                .map_err(|_| invalid_hint(&format!("{name} must be a string")))
        })
        .transpose()
}

fn parse_boolean_hint(hints: &HashMap<String, OwnedValue>, name: &str) -> fdo::Result<bool> {
    hints
        .get(name)
        .map(|value| {
            bool::try_from(value).map_err(|_| invalid_hint(&format!("{name} must be a boolean")))
        })
        .transpose()
        .map(|value| value.unwrap_or(false))
}

fn parse_string_hints(
    hints: &HashMap<String, OwnedValue>,
) -> fdo::Result<BTreeMap<String, String>> {
    const STRING_HINTS: &[&str] = &[
        "desktop-entry",
        "category",
        "sound-name",
        "sound-file",
        "image-path",
        "image_path",
        "x-canonical-private-synchronous",
        "x-canonical-synchronous",
    ];
    STRING_HINTS
        .iter()
        .filter_map(|name| {
            hints.get(*name).map(|value| {
                String::try_from(value.clone())
                    .map(|text| ((*name).to_owned(), text))
                    .map_err(|_| invalid_hint(&format!("{name} must be a string")))
            })
        })
        .collect()
}

fn validate_boolean_hints(hints: &HashMap<String, OwnedValue>) -> fdo::Result<()> {
    for name in [
        "suppress-sound",
        "transient",
        "resident",
        "action-icons",
        "x-canonical-private-icon-only",
        "x-canonical-private-suppress-sound",
    ] {
        if let Some(value) = hints.get(name) {
            bool::try_from(value)
                .map_err(|_| invalid_hint(&format!("{name} must be a boolean")))?;
        }
    }
    Ok(())
}

fn parse_image_hint(
    hints: &mut HashMap<String, OwnedValue>,
) -> fdo::Result<Option<notify::ImageData>> {
    if hints.contains_key("image-data") && hints.contains_key("image_data") {
        return Err(invalid_hint("provide only one image-data hint"));
    }
    let value = hints
        .remove("image-data")
        .or_else(|| hints.remove("image_data"));
    let Some(value) = value else {
        return Ok(None);
    };
    let structure = zbus::zvariant::Structure::try_from(value)
        .map_err(|_| invalid_hint("image-data must have signature (iiibiiay)"))?;
    let mut fields = structure.into_fields();
    if fields.len() != 7 {
        return Err(invalid_hint("image-data must have seven fields"));
    }
    let read_i32 = |index: usize| {
        i32::try_from(fields[index].clone()).map_err(|_| invalid_hint("invalid image-data field"))
    };
    let width = read_i32(0)?;
    let height = read_i32(1)?;
    let rowstride = read_i32(2)?;
    let has_alpha =
        bool::try_from(fields[3].clone()).map_err(|_| invalid_hint("invalid image alpha flag"))?;
    let bits = read_i32(4)?;
    let channels = read_i32(5)?;
    let byte_value = fields
        .pop()
        .ok_or_else(|| invalid_hint("image data missing"))?;
    let zbus::zvariant::Value::Array(byte_array) = byte_value else {
        return Err(invalid_hint("image bytes must be ay"));
    };
    if byte_array.len() > notify::MAX_IMAGE_BYTES {
        return Err(invalid_hint("image payload exceeds the size limit"));
    }
    let bytes = Vec::<u8>::try_from(zbus::zvariant::Value::Array(byte_array))
        .map_err(|_| invalid_hint("image bytes must be ay"))?;
    validate_image(width, height, rowstride, has_alpha, bits, channels, &bytes)
        .map(Some)
        .map_err(|error| invalid_hint(&error.to_string()))
}

fn invalid_hint(message: &str) -> fdo::Error {
    fdo::Error::InvalidArgs(message.to_owned())
}

impl Notifications {
    pub fn lock(&self) -> fdo::Result<std::sync::MutexGuard<'_, NotificationStore>> {
        self.store
            .lock()
            .map_err(|_| fdo::Error::Failed("notification state unavailable".into()))
    }
}

fn close_event_reason(event: &notify::NotificationEvent) -> u32 {
    match event {
        notify::NotificationEvent::Closed { reason, .. } => *reason as u32,
        _ => CloseReason::Undefined as u32,
    }
}
