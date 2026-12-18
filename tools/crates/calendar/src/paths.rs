use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

const ROOT_OVERRIDE_VARIABLE: &str = "LUMEN_CALENDAR_DIR";
const DEFAULT_ROOT_FOLDER: &str = "Calendars";
const CONFIG_FILE: &str = "lumen/calendar.yaml";

/// Calendar root directory and settings file shared by every calendar tool.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CalendarPaths {
    pub root: PathBuf,
    pub config: PathBuf,
}

impl CalendarPaths {
    /// `$LUMEN_CALENDAR_DIR` (default `~/Calendars`) and
    /// `$XDG_CONFIG_HOME/lumen/calendar.yaml` (default `~/.config/...`).
    pub fn from_env() -> io::Result<Self> {
        Self::from_lookup(|name| std::env::var_os(name))
    }

    fn from_lookup(lookup: impl Fn(&str) -> Option<OsString>) -> io::Result<Self> {
        let non_empty = |name: &str| lookup(name).filter(|value| !value.is_empty());
        let root = match non_empty(ROOT_OVERRIDE_VARIABLE) {
            Some(root) => PathBuf::from(root),
            None => home(&lookup)?.join(DEFAULT_ROOT_FOLDER),
        };
        Ok(Self {
            root,
            config: config_home_from(&lookup)?.join(CONFIG_FILE),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config(&self) -> &Path {
        &self.config
    }
}

/// `$XDG_CONFIG_HOME`, or `~/.config` when it is unset or empty.
pub fn config_home() -> io::Result<PathBuf> {
    config_home_from(|name| std::env::var_os(name))
}

fn config_home_from(lookup: impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    match lookup("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
        Some(path) => Ok(PathBuf::from(path)),
        None => home(&lookup).map(|home| home.join(".config")),
    }
}

fn home(lookup: &impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    lookup("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

    use super::CalendarPaths;

    fn resolve(variables: &[(&str, &str)]) -> std::io::Result<CalendarPaths> {
        let variables = variables
            .iter()
            .map(|(name, value)| (name.to_string(), OsString::from(value)))
            .collect::<BTreeMap<_, _>>();
        CalendarPaths::from_lookup(|name| variables.get(name).cloned())
    }

    #[test]
    fn defaults_to_home_directories() {
        let paths = resolve(&[("HOME", "/home/me")]).unwrap();
        assert_eq!(paths.root, PathBuf::from("/home/me/Calendars"));
        assert_eq!(
            paths.config,
            PathBuf::from("/home/me/.config/lumen/calendar.yaml")
        );
    }

    #[test]
    fn environment_overrides_need_no_home() {
        let paths = resolve(&[
            ("LUMEN_CALENDAR_DIR", "/data/cal"),
            ("XDG_CONFIG_HOME", "/cfg"),
        ])
        .unwrap();
        assert_eq!(paths.root, PathBuf::from("/data/cal"));
        assert_eq!(paths.config, PathBuf::from("/cfg/lumen/calendar.yaml"));
    }

    #[test]
    fn empty_config_home_falls_back_to_home() {
        let paths = resolve(&[("HOME", "/home/me"), ("XDG_CONFIG_HOME", "")]).unwrap();
        assert_eq!(
            paths.config,
            PathBuf::from("/home/me/.config/lumen/calendar.yaml")
        );
    }

    #[test]
    fn missing_home_is_an_error_not_a_panic() {
        assert!(resolve(&[]).is_err());
    }
}
