use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

use config::{config_home_from, write_atomic};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const CONFIG_VERSION: u8 = 1;
const CONFIG_FILE: &str = "lumen/notify.yaml";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationConfig {
    version: u8,
    zen: bool,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            zen: false,
            extra: BTreeMap::new(),
        }
    }
}

impl NotificationConfig {
    pub fn load(path: &Path) -> io::Result<Self> {
        let contents = match fs::read_to_string(path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let config: Self = serde_saphyr::from_str(&contents)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if config.version != CONFIG_VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unsupported notification config version {}", config.version),
            ));
        }
        Ok(config)
    }

    pub fn zen(&self) -> bool {
        self.zen
    }

    pub fn set_zen(&mut self, zen: bool) {
        self.zen = zen;
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        let contents = serde_saphyr::to_string(self)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_atomic(path, contents.as_bytes())
    }
}

pub fn notification_config_path() -> io::Result<PathBuf> {
    config_path_from(|name| std::env::var_os(name))
}

fn config_path_from(lookup: impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    Ok(config_home_from(lookup)?.join(CONFIG_FILE))
}

#[cfg(test)]
mod tests {
    use super::{NotificationConfig, config_path_from};
    use std::{
        collections::BTreeMap,
        ffi::OsString,
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "lumen-notify-config-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            Self(path)
        }

        fn config(&self) -> PathBuf {
            self.0.join("lumen/notify.yaml")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_config_defaults_to_zen_off_and_runtime_changes_persist() {
        let fixture = Fixture::new();
        let mut config = NotificationConfig::load(&fixture.config()).unwrap();
        assert!(!config.zen());

        config.set_zen(true);
        config.save(&fixture.config()).unwrap();

        assert!(NotificationConfig::load(&fixture.config()).unwrap().zen());
    }

    #[test]
    fn updates_preserve_unknown_config_values() {
        let fixture = Fixture::new();
        fs::create_dir_all(fixture.config().parent().unwrap()).unwrap();
        fs::write(
            fixture.config(),
            "version: 1\nzen: false\nuser-note: keep\n",
        )
        .unwrap();

        let mut config = NotificationConfig::load(&fixture.config()).unwrap();
        config.set_zen(true);
        config.save(&fixture.config()).unwrap();

        let contents = fs::read_to_string(fixture.config()).unwrap();
        assert!(contents.contains("user-note: keep"));
        assert!(NotificationConfig::load(&fixture.config()).unwrap().zen());
    }

    #[test]
    fn config_path_uses_xdg_config_home_or_home_fallback() {
        let variables = BTreeMap::from([
            ("HOME".to_owned(), OsString::from("/home/me")),
            ("XDG_CONFIG_HOME".to_owned(), OsString::from("/config")),
        ]);
        assert_eq!(
            config_path_from(|name| variables.get(name).cloned()).unwrap(),
            PathBuf::from("/config/lumen/notify.yaml")
        );
        let variables = BTreeMap::from([("HOME".to_owned(), OsString::from("/home/me"))]);
        assert_eq!(
            config_path_from(|name| variables.get(name).cloned()).unwrap(),
            PathBuf::from("/home/me/.config/lumen/notify.yaml")
        );
    }
}
