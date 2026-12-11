use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// Replace a file without exposing a partially written calendar. The temporary
/// file is created beside the destination so rename stays on one filesystem.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "calendar path has no filename")
    })?;

    let (temporary, mut file) = create_temporary(parent, name)?;
    let result = (|| {
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)?;
        sync_directory(parent)?;
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn create_temporary(parent: &Path, name: &std::ffi::OsStr) -> io::Result<(PathBuf, File)> {
    for _ in 0..128 {
        let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let mut temporary_name = name.to_os_string();
        temporary_name.push(format!(".lumen-{}-{serial}.tmp", std::process::id()));
        let path = parent.join(temporary_name);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique temporary calendar file",
    ))
}

#[cfg(unix)]
fn sync_directory(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{fs, time::SystemTime};

    use super::write_atomic;

    #[test]
    fn atomically_replaces_contents_and_leaves_no_temporary_file() {
        let directory = std::env::temp_dir().join(format!(
            "lumen-calendar-write-{}-{:?}",
            std::process::id(),
            SystemTime::now()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("events.ics");
        fs::write(&path, b"old").unwrap();

        write_atomic(&path, b"new calendar\r\n").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"new calendar\r\n");
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 1);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn failed_write_to_missing_parent_keeps_destination_absent() {
        let directory = std::env::temp_dir().join(format!(
            "lumen-calendar-missing-{}-{:?}",
            std::process::id(),
            SystemTime::now()
        ));
        let path = directory.join("events.ics");

        assert!(write_atomic(&path, b"calendar").is_err());
        assert!(!path.exists());
    }
}
