use std::{ffi::OsString, io, path::PathBuf};

/// Resolves `HOME`, treating an empty value as unset.
pub fn home_from(lookup: &impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    lookup("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))
}

/// Resolves the config directory from the process environment.
pub fn config_home() -> io::Result<PathBuf> {
    config_home_from(|name| std::env::var_os(name))
}

/// Uses non-empty `XDG_CONFIG_HOME` verbatim, falling back to `HOME/.config`.
pub fn config_home_from(lookup: impl Fn(&str) -> Option<OsString>) -> io::Result<PathBuf> {
    match lookup("XDG_CONFIG_HOME").filter(|directory| !directory.is_empty()) {
        Some(directory) => Ok(PathBuf::from(directory)),
        None => home_from(&lookup).map(|home| home.join(".config")),
    }
}

#[cfg(test)]
mod tests {
    use std::{ffi::OsString, io, path::PathBuf};

    use super::{config_home_from, home_from};

    #[test]
    fn unset_or_empty_config_home_falls_back_to_home() {
        for config_home in [None, Some(OsString::new())] {
            let lookup = |name: &str| match name {
                "HOME" => Some(OsString::from("relative-home")),
                "XDG_CONFIG_HOME" => config_home.clone(),
                _ => None,
            };
            assert_eq!(
                config_home_from(lookup).unwrap(),
                PathBuf::from("relative-home/.config")
            );
        }
    }

    #[test]
    fn relative_config_home_does_not_require_home() {
        let lookup = |name: &str| {
            assert_eq!(name, "XDG_CONFIG_HOME");
            Some(OsString::from("relative-config"))
        };
        assert_eq!(
            config_home_from(lookup).unwrap(),
            PathBuf::from("relative-config")
        );
    }

    #[test]
    fn unset_or_empty_home_is_not_found() {
        for home in [None, Some(OsString::new())] {
            let lookup = |name: &str| match name {
                "HOME" => home.clone(),
                _ => None,
            };
            assert_eq!(
                home_from(&lookup).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
            assert_eq!(
                config_home_from(lookup).unwrap_err().kind(),
                io::ErrorKind::NotFound
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn paths_preserve_non_unicode_environment_values() {
        use std::os::unix::ffi::OsStringExt;

        let value = OsString::from_vec(b"directory-\xff".to_vec());
        let home = |name: &str| (name == "HOME").then(|| value.clone());
        let config_home = |name: &str| (name == "XDG_CONFIG_HOME").then(|| value.clone());
        assert_eq!(home_from(&home).unwrap(), PathBuf::from(&value));
        assert_eq!(
            config_home_from(home).unwrap(),
            PathBuf::from(&value).join(".config")
        );
        assert_eq!(config_home_from(config_home).unwrap(), PathBuf::from(value));
    }
}
