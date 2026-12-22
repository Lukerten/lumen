use super::*;
use dbus::{FREEDESKTOP_INTERFACE, control::ControlProxy};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zbus::{Proxy, zvariant::OwnedValue};

#[test]
fn args_default_to_server_and_accept_client_and_verbose_flags() {
    let defaults = parse_args(Vec::<String>::new()).unwrap();
    assert!(!defaults.client);
    assert!(!defaults.verbose);
    assert!(parse_args(["--verbose".into()]).unwrap().verbose);
    let client = parse_args(["--client".into(), "-v".into()]).unwrap();
    assert!(client.client);
    assert!(client.verbose);
    assert!(parse_args(["--unexpected".into()]).is_err());
}

struct PrivateBus(Child);
impl PrivateBus {
    fn start() -> (Self, String) {
        let mut command = Command::new("dbus-daemon");
        if let Some(config) = std::env::var_os("DBUS_SESSION_CONFIG") {
            command.arg(format!("--config-file={}", config.to_string_lossy()));
        } else {
            command.arg("--session");
        }
        let mut child = command
            .args(["--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("dbus-daemon available");
        let address = BufReader::new(child.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        let address = address.split(';').next().unwrap().to_owned();
        (Self(child), address)
    }
}
impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct TestConfig(PathBuf);

impl TestConfig {
    fn new() -> Self {
        let id = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!("notifyd-test-{}-{id}.yaml", std::process::id())))
    }
}

impl Drop for TestConfig {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

async fn assert_notification_bodies(proxy: &Proxy<'_>, control: &ControlProxy<'_>) {
    let cases = [
        (
            "Fish & chips, 2 < 3 > 1",
            "Fish &amp; chips, 2 &lt; 3 &gt; 1",
        ),
        ("<b>Fish & chips</b>", "<b>Fish &amp; chips</b>"),
        ("<b>broken</i>", "&lt;b&gt;broken&lt;/i&gt;"),
        (
            "<script>unsafe</script>",
            "&lt;script&gt;unsafe&lt;/script&gt;",
        ),
        (
            "<img src='file:///tmp/image.png'>",
            "&lt;img src='file:///tmp/image.png'&gt;",
        ),
    ];
    let hints = HashMap::<String, OwnedValue>::new();
    for (body, expected) in cases {
        let args = (
            "test",
            0u32,
            "",
            "summary",
            body,
            &[] as &[String],
            &hints,
            0i32,
        );
        let id: u32 = proxy.call("Notify", &args).await.unwrap();
        let snapshot = control.get_snapshot().await.unwrap();
        let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        let notification = snapshot["notifications"]
            .as_array()
            .unwrap()
            .iter()
            .find(|notification| notification["id"] == id)
            .unwrap();
        assert_eq!(notification["body"], expected);
    }
}

async fn start_server(address: &str, config: &TestConfig) -> (Connection, Notifications) {
    let server_service = Notifications::new(config.0.clone()).unwrap();
    let server = zbus::connection::Builder::address(address)
        .unwrap()
        .build()
        .await
        .unwrap();
    server
        .object_server()
        .at(OBJECT_PATH, server_service.clone())
        .await
        .unwrap();
    server
        .object_server()
        .at(
            OBJECT_PATH,
            RuntimeControl::new(server_service.clone(), server.clone()),
        )
        .await
        .unwrap();
    tokio::spawn(control::broadcast_state_changes(
        server.clone(),
        server_service.subscribe(),
    ));
    server.request_name(SERVICE).await.unwrap();
    (server, server_service)
}

#[tokio::test]
async fn watcher_refreshes_when_a_new_owner_appears_without_a_mutation() {
    let (_bus, address) = PrivateBus::start();
    let config = TestConfig::new();
    let (server, _) = start_server(&address, &config).await;
    let client = zbus::connection::Builder::address(address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    let proxy = ControlProxy::new(&client).await.unwrap();
    let (updates, mut observed) = tokio::sync::watch::channel(None);
    let watcher = proxy.watch_updates(async |connected| {
        if connected {
            let (snapshot, _) = proxy.get_live_snapshot(0).await?;
            updates.send_replace(Some(snapshot));
        } else {
            updates.send_replace(None);
        }
        Ok(())
    });

    let owner_changes = async {
        observed.changed().await.unwrap();
        assert!(observed.borrow().is_some());
        server.release_name(SERVICE).await.unwrap();
        observed.changed().await.unwrap();
        assert!(observed.borrow().is_none());
        let (_replacement, _) = start_server(&address, &config).await;
        observed.changed().await.unwrap();
        assert!(observed.borrow().is_some());
        proxy.set_zen(true).await.unwrap();
        observed.changed().await.unwrap();
        assert!(
            observed
                .borrow()
                .as_ref()
                .unwrap()
                .contains(r#""zen":true"#)
        );
    };
    tokio::select! {
        result = watcher => panic!("watcher finished unexpectedly: {result:?}"),
        result = tokio::time::timeout(Duration::from_secs(2), owner_changes) => result.unwrap(),
    }
}

#[tokio::test]
async fn private_bus_protocol_validation_sender_scope_and_zen_control() {
    let (_bus, address) = PrivateBus::start();
    let config = TestConfig::new();
    let (_server, server_service) = start_server(&address, &config).await;
    let client = zbus::connection::Builder::address(address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    let proxy = Proxy::new(&client, SERVICE, OBJECT_PATH, FREEDESKTOP_INTERFACE)
        .await
        .unwrap();
    let control = ControlProxy::new(&client).await.unwrap();
    let mut state_changed = control.receive_state_changed().await.unwrap();
    let info: (String, String, String, String) =
        proxy.call("GetServerInformation", &()).await.unwrap();
    assert_eq!(info.0, "Lumen notifyd");
    let capabilities: Vec<String> = proxy.call("GetCapabilities", &()).await.unwrap();
    assert!(capabilities.contains(&"actions".to_owned()));

    let mut closed = proxy.receive_signal("NotificationClosed").await.unwrap();
    let actions = vec!["open".to_owned(), "Open".to_owned()];
    let hints = HashMap::<String, OwnedValue>::new();
    let args = (
        "test",
        0u32,
        "",
        "summary",
        "body",
        actions.as_slice(),
        &hints,
        0i32,
    );
    assert!(!control.get_zen().await.unwrap());
    control.set_zen(true).await.unwrap();
    assert!(control.get_zen().await.unwrap());
    assert!(Notifications::new(config.0.clone()).unwrap().zen().unwrap());
    let held_id: u32 = proxy.call("Notify", &args).await.unwrap();
    assert_eq!(
        server_service.notification(held_id).unwrap().lifecycle,
        notify::Lifecycle::Held
    );
    let held_snapshot = control.get_snapshot().await.unwrap();
    let held_snapshot: serde_json::Value = serde_json::from_str(&held_snapshot).unwrap();
    assert_eq!(held_snapshot["zen"], true);
    assert!(
        held_snapshot["notifications"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(held_snapshot["held"][0]["id"], held_id);
    assert!(held_snapshot["held"][0]["receivedAtMs"].as_u64().unwrap() > 0);
    control.toggle_zen().await.unwrap();
    assert!(!Notifications::new(config.0.clone()).unwrap().zen().unwrap());
    assert!(!control.get_zen().await.unwrap());
    assert_eq!(
        server_service.notification(held_id).unwrap().lifecycle,
        notify::Lifecycle::Ready
    );
    let ready_snapshot = control.get_snapshot().await.unwrap();
    let ready_snapshot: serde_json::Value = serde_json::from_str(&ready_snapshot).unwrap();
    assert_eq!(ready_snapshot["zen"], false);
    assert!(ready_snapshot["held"].as_array().unwrap().is_empty());
    let ready_snapshot = ready_snapshot["notifications"].as_array().unwrap();
    assert_eq!(ready_snapshot[0]["id"], held_id);
    assert_eq!(ready_snapshot[0]["lifecycle"], "ready");
    control.presented(held_id, 5_000).await.unwrap();
    let presented_snapshot = control.get_snapshot().await.unwrap();
    let presented_snapshot: serde_json::Value = serde_json::from_str(&presented_snapshot).unwrap();
    assert_eq!(
        presented_snapshot["notifications"][0]["lifecycle"],
        "presented"
    );
    tokio::time::timeout(Duration::from_secs(2), state_changed.next())
        .await
        .unwrap()
        .unwrap();
    let (snapshot, history_revision) = control.get_live_snapshot(0).await.unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(snapshot["type"], "snapshot");
    assert!(snapshot.get("history").is_none());
    assert_eq!(history_revision, 0);

    let id: u32 = proxy.call("Notify", &args).await.unwrap();
    let replacement_args = (
        "test",
        id,
        "",
        "updated",
        "body",
        actions.as_slice(),
        &hints,
        0i32,
    );
    let previous_generation = server_service.notification(id).unwrap().generation;
    let replacement_id: u32 = proxy.call("Notify", &replacement_args).await.unwrap();
    assert_eq!(replacement_id, id);
    assert_eq!(
        server_service
            .notification(id)
            .unwrap()
            .input
            .actions
            .first()
            .unwrap()
            .key,
        "open"
    );
    let mut action_invoked = proxy.receive_signal("ActionInvoked").await.unwrap();
    control.presented(id, 5_000).await.unwrap();
    assert!(
        control
            .invoke_action_at(id, previous_generation, "open")
            .await
            .is_err()
    );
    let replacement_generation = server_service.notification(id).unwrap().generation;
    control
        .invoke_action_at(id, replacement_generation, "open")
        .await
        .unwrap();
    let (snapshot, revision) = control.get_live_snapshot(0).await.unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert_eq!(snapshot["history"][0]["id"], id);
    let (snapshot, same_revision) = control.get_live_snapshot(revision).await.unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert!(snapshot.get("history").is_none());
    assert_eq!(same_revision, revision);
    let action_signal = tokio::time::timeout(Duration::from_secs(2), action_invoked.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        action_signal.body().deserialize::<(u32, String)>().unwrap(),
        (id, "open".to_owned())
    );
    let action_closed = tokio::time::timeout(Duration::from_secs(2), closed.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        action_closed.body().deserialize::<(u32, u32)>().unwrap(),
        (id, notify::CloseReason::Dismissed as u32)
    );
    assert!(server_service.notification(id).is_none());

    let resident_hints =
        HashMap::<String, OwnedValue>::from([("resident".into(), OwnedValue::from(true))]);
    let resident_args = (
        "test",
        0u32,
        "",
        "resident",
        "keep after action",
        actions.as_slice(),
        &resident_hints,
        0i32,
    );
    let resident_id: u32 = proxy.call("Notify", &resident_args).await.unwrap();
    let mut resident_action_invoked = proxy.receive_signal("ActionInvoked").await.unwrap();
    control.presented(resident_id, 5_000).await.unwrap();
    control.invoke_action(resident_id, "open").await.unwrap();
    let resident_action_signal =
        tokio::time::timeout(Duration::from_secs(2), resident_action_invoked.next())
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        resident_action_signal
            .body()
            .deserialize::<(u32, String)>()
            .unwrap(),
        (resident_id, "open".to_owned())
    );
    assert!(server_service.notification(resident_id).is_some());
    assert!(
        tokio::time::timeout(Duration::from_millis(100), closed.next())
            .await
            .is_err(),
        "resident notifications must remain after action invocation"
    );

    let odd_actions = vec!["missing-label".to_owned()];
    let bad_args = (
        "test",
        0u32,
        "",
        "summary",
        "body",
        odd_actions.as_slice(),
        &hints,
        0i32,
    );
    assert!(proxy.call::<_, _, u32>("Notify", &bad_args).await.is_err());
    let bad_timeout = (
        "test",
        0u32,
        "",
        "summary",
        "body",
        &[] as &[String],
        &hints,
        -2i32,
    );
    assert!(
        proxy
            .call::<_, _, u32>("Notify", &bad_timeout)
            .await
            .is_err()
    );

    let mut urgency_hints = HashMap::<String, OwnedValue>::new();
    urgency_hints.insert("urgency".into(), OwnedValue::from(true));
    let bad_hint = (
        "test",
        0u32,
        "",
        "summary",
        "body",
        &[] as &[String],
        &urgency_hints,
        0i32,
    );
    assert!(proxy.call::<_, _, u32>("Notify", &bad_hint).await.is_err());

    let unknown_hints = (0..65)
        .map(|index| (format!("unknown-{index}"), OwnedValue::from(true)))
        .collect::<HashMap<_, _>>();
    let too_many_hints = (
        "test",
        0u32,
        "",
        "too many hints",
        "body",
        &[] as &[String],
        &unknown_hints,
        0i32,
    );
    assert!(
        proxy
            .call::<_, _, u32>("Notify", &too_many_hints)
            .await
            .is_err()
    );
    let one_unknown_hint = HashMap::<String, OwnedValue>::from([(
        "unsupported-extension".into(),
        OwnedValue::from(true),
    )]);
    let unsupported_hint_args = (
        "test",
        0u32,
        "",
        "unknown hint",
        "ignored",
        &[] as &[String],
        &one_unknown_hint,
        0i32,
    );
    assert!(
        proxy
            .call::<_, _, u32>("Notify", &unsupported_hint_args)
            .await
            .is_ok()
    );
    let wrong_activation_type =
        HashMap::<String, OwnedValue>::from([("activation-token".into(), OwnedValue::from(true))]);
    let malformed_activation = (
        "test",
        0u32,
        "",
        "bad activation",
        "body",
        &[] as &[String],
        &wrong_activation_type,
        0i32,
    );
    assert!(
        proxy
            .call::<_, _, u32>("Notify", &malformed_activation)
            .await
            .is_err()
    );
    let valid_activation = HashMap::<String, OwnedValue>::from([(
        "activation-token".into(),
        OwnedValue::try_from(zbus::zvariant::Value::from("token".to_owned())).unwrap(),
    )]);
    let activation_args = (
        "test",
        0u32,
        "",
        "activation",
        "body",
        &[] as &[String],
        &valid_activation,
        0i32,
    );
    let activation_id: u32 = proxy.call("Notify", &activation_args).await.unwrap();
    assert_eq!(
        server_service
            .notification(activation_id)
            .unwrap()
            .input
            .activation_token
            .as_deref(),
        Some("token")
    );

    let image_payload =
        zbus::zvariant::Structure::from((1i32, 1i32, 3i32, false, 8i32, 3i32, vec![0u8; 2]));
    let mut malformed_image_hints = HashMap::<String, OwnedValue>::new();
    malformed_image_hints.insert(
        "image-data".into(),
        OwnedValue::try_from(zbus::zvariant::Value::Structure(image_payload)).unwrap(),
    );
    let malformed_image = (
        "test",
        0u32,
        "",
        "summary",
        "body",
        &[] as &[String],
        &malformed_image_hints,
        0i32,
    );
    assert!(
        proxy
            .call::<_, _, u32>("Notify", &malformed_image)
            .await
            .is_err()
    );

    let valid_image =
        zbus::zvariant::Structure::from((1i32, 1i32, 3i32, false, 8i32, 3i32, vec![0u8; 3]));
    let mut valid_image_hints = HashMap::<String, OwnedValue>::new();
    valid_image_hints.insert(
        "image-data".into(),
        OwnedValue::try_from(zbus::zvariant::Value::Structure(valid_image)).unwrap(),
    );
    let image_args = (
        "test",
        0u32,
        "",
        "image",
        "body",
        &[] as &[String],
        &valid_image_hints,
        0i32,
    );
    let image_id: u32 = proxy.call("Notify", &image_args).await.unwrap();
    let generation = server_service.notification(image_id).unwrap().generation;
    let (live, _) = control.get_live_snapshot(0).await.unwrap();
    assert!(!live.contains("data:image"));
    assert!(
        control
            .get_image(image_id, generation)
            .await
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    assert!(
        control
            .get_image(image_id, generation + 1)
            .await
            .unwrap()
            .is_empty()
    );
    let retained_image = server_service
        .notification(image_id)
        .unwrap()
        .input
        .image
        .unwrap();
    assert_eq!(
        (
            retained_image.width,
            retained_image.height,
            retained_image.rowstride,
            retained_image.has_alpha,
            retained_image.bits_per_sample,
            retained_image.channels,
            retained_image.bytes,
        ),
        (1, 1, 3, false, 8, 3, vec![0u8; 3])
    );
    let _: () = proxy.call("CloseNotification", &(image_id,)).await.unwrap();
    let close_signal = tokio::time::timeout(Duration::from_secs(2), closed.next())
        .await
        .unwrap()
        .unwrap();
    let close: (u32, u32) = close_signal.body().deserialize().unwrap();
    assert_eq!(close, (image_id, 3));

    assert_notification_bodies(&proxy, &control).await;

    let disconnected = zbus::connection::Builder::address(address.as_str())
        .unwrap()
        .build()
        .await
        .unwrap();
    let disconnected_proxy = Proxy::new(&disconnected, SERVICE, OBJECT_PATH, FREEDESKTOP_INTERFACE)
        .await
        .unwrap();
    let owned_by_primary_args = (
        "primary",
        0u32,
        "",
        "primary notification",
        "must survive other owner",
        &[] as &[String],
        &hints,
        0i32,
    );
    let primary_id: u32 = proxy.call("Notify", &owned_by_primary_args).await.unwrap();
    let owned_args = (
        "sender",
        primary_id,
        "",
        "owner",
        "close",
        &[] as &[String],
        &hints,
        0i32,
    );
    let owned_id: u32 = disconnected_proxy
        .call("Notify", &owned_args)
        .await
        .unwrap();
    assert_ne!(owned_id, primary_id);
    let _: () = disconnected_proxy
        .call("CloseNotification", &(primary_id,))
        .await
        .unwrap();
    assert!(server_service.notification(primary_id).is_some());
    drop(disconnected_proxy);
    drop(disconnected);
    assert!(
        tokio::time::timeout(Duration::from_millis(100), closed.next())
            .await
            .is_err(),
        "disconnecting the notification sender must not close its notification"
    );
    assert!(server_service.notification(owned_id).is_some());
    assert!(server_service.notification(primary_id).is_some());

    let timeout_args = (
        "timer",
        0u32,
        "",
        "timeout",
        "expire after presentation",
        &[] as &[String],
        &hints,
        30i32,
    );
    let timed_id: u32 = proxy.call("Notify", &timeout_args).await.unwrap();
    control.presented(timed_id, 5_000).await.unwrap();
    let timed_closed = tokio::time::timeout(Duration::from_secs(2), closed.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        timed_closed.body().deserialize::<(u32, u32)>().unwrap(),
        (timed_id, 1)
    );
    assert!(server_service.notification(timed_id).is_none());
    let history_snapshot = control.get_snapshot().await.unwrap();
    let history_snapshot: serde_json::Value = serde_json::from_str(&history_snapshot).unwrap();
    assert!(
        history_snapshot["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == timed_id)
    );
    assert!(
        !history_snapshot["notifications"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == timed_id)
    );
    control.clear(timed_id).await.unwrap();
    let cleared_snapshot = control.get_snapshot().await.unwrap();
    let cleared_snapshot: serde_json::Value = serde_json::from_str(&cleared_snapshot).unwrap();
    assert!(
        !cleared_snapshot["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == timed_id)
    );

    let dismiss_args = (
        "ui",
        0u32,
        "",
        "dismiss",
        "dismiss through notifyctl",
        &[] as &[String],
        &hints,
        0i32,
    );
    let dismiss_id: u32 = proxy.call("Notify", &dismiss_args).await.unwrap();
    control.dismiss(dismiss_id).await.unwrap();
    let dismissed = tokio::time::timeout(Duration::from_secs(2), closed.next())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        dismissed.body().deserialize::<(u32, u32)>().unwrap(),
        (dismiss_id, 2)
    );
    assert!(server_service.notification(dismiss_id).is_none());
    let dismissed_snapshot = control.get_snapshot().await.unwrap();
    let dismissed_snapshot: serde_json::Value = serde_json::from_str(&dismissed_snapshot).unwrap();
    assert!(
        dismissed_snapshot["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == dismiss_id)
    );

    control
        .dismiss_many(&[owned_id, dismiss_id, primary_id])
        .await
        .unwrap();
    for id in [owned_id, primary_id] {
        let signal = tokio::time::timeout(Duration::from_secs(2), closed.next())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(signal.body().deserialize::<(u32, u32)>().unwrap(), (id, 2));
        assert!(server_service.notification(id).is_none());
    }

    let center_id: u32 = proxy.call("Notify", &args).await.unwrap();
    let generation = server_service.notification(center_id).unwrap().generation;
    control
        .seen_in_center(&[(center_id, generation - 1)])
        .await
        .unwrap();
    assert_eq!(
        server_service.notification(center_id).unwrap().lifecycle,
        notify::Lifecycle::Ready
    );
    control
        .seen_in_center(&[(center_id, generation)])
        .await
        .unwrap();
    let snapshot = control.get_snapshot().await.unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    assert!(
        snapshot["retained"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == center_id && item["actions"][0]["key"] == "open")
    );
    assert!(
        !snapshot["notifications"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == center_id)
    );
    assert!(
        tokio::time::timeout(Duration::from_millis(100), closed.next())
            .await
            .is_err(),
        "delivery to the center must not close the notification"
    );

    control.clear_many(&[center_id, dismiss_id]).await.unwrap();
    let snapshot = control.get_snapshot().await.unwrap();
    let snapshot: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
    for (group, id) in [("retained", center_id), ("history", dismiss_id)] {
        assert!(
            !snapshot[group]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == id),
            "bulk clear should remove notification {id} from {group}",
        );
    }
}
