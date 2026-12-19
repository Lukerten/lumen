use crate::service::Notifications;
use zbus::{fdo, interface};

#[derive(Clone)]
pub struct RuntimeControl {
    service: Notifications,
}

impl RuntimeControl {
    pub fn new(service: Notifications) -> Self {
        Self { service }
    }
}

#[interface(name = "org.lumen.Notifications.Control1")]
impl RuntimeControl {
    fn get_zen(&self) -> fdo::Result<bool> {
        self.service.zen()
    }

    fn set_zen(&self, enabled: bool) -> fdo::Result<()> {
        self.service.set_zen(enabled)
    }
}
