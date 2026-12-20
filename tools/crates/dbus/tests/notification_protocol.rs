use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

use dbus::{
    CONTROL_INTERFACE, OBJECT_PATH, SERVICE,
    control::ControlProxy,
    freedesktop::{Notification, NotificationSender},
};
use zbus::{blocking::connection::Builder, proxy::Defaults, zvariant::OwnedValue};

#[test]
fn control_proxy_uses_the_shared_endpoint() {
    assert_eq!(
        ControlProxy::INTERFACE.as_ref().unwrap().as_str(),
        CONTROL_INTERFACE
    );
    assert_eq!(
        ControlProxy::DESTINATION.as_ref().unwrap().as_str(),
        SERVICE
    );
    assert_eq!(ControlProxy::PATH.as_ref().unwrap().as_str(), OBJECT_PATH);
}

#[test]
fn sender_can_retry_after_the_service_appears() {
    let (_bus, address) = PrivateBus::start();
    let connection = Builder::address(address.as_str()).unwrap().build().unwrap();
    let sender = NotificationSender::from_connection(connection);
    let notification = Notification {
        app_name: "test app",
        replaces_id: u32::MAX,
        app_icon: "test icon",
        summary: "test summary",
        body: "test body",
        actions: &["open", "Open"],
        hints: &HashMap::from([("urgency".into(), OwnedValue::from(2u8))]),
        expire_timeout: -1,
    };

    assert!(sender.send(&notification).is_err());
    let _server = Builder::address(address.as_str())
        .unwrap()
        .name("org.freedesktop.Notifications")
        .unwrap()
        .serve_at("/org/freedesktop/Notifications", NotificationService)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(sender.send(&notification).unwrap(), 42);
}

struct NotificationService;

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl NotificationService {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: &str,
        replaces_id: u32,
        app_icon: &str,
        summary: &str,
        body: &str,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        assert_eq!(
            (app_name, app_icon, summary, body),
            ("test app", "test icon", "test summary", "test body")
        );
        assert_eq!(replaces_id, u32::MAX);
        assert_eq!(actions, ["open", "Open"]);
        assert_eq!(u8::try_from(&hints["urgency"]).unwrap(), 2);
        assert_eq!(expire_timeout, -1);
        42
    }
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
        let mut bus = Self(
            command
                .args(["--nofork", "--print-address=1"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon available"),
        );
        let address = BufReader::new(bus.0.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        (bus, address.split(';').next().unwrap().to_owned())
    }
}

impl Drop for PrivateBus {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
