use std::{
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

const TEMPORARY_FILE_ATTEMPTS: u32 = 128;

/// Atomically replaces a file without creating its parent or acquiring a lock.
///
/// On Unix, a directory sync error is returned even though the file has already
/// been replaced.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let filename = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no filename"))?;
    let parent = parent_directory(path);
    let (temporary_path, file) = create_temporary(parent, filename)?;
    if let Err(error) = replace_file(path, contents, &temporary_path, file) {
        let _ = fs::remove_file(&temporary_path);
        return Err(error);
    }
    sync_directory(parent)
}

fn parent_directory(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn replace_file(
    path: &Path,
    contents: &[u8],
    temporary_path: &Path,
    mut file: File,
) -> io::Result<()> {
    if let Ok(metadata) = fs::metadata(path) {
        file.set_permissions(metadata.permissions())?;
    }
    file.write_all(contents)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary_path, path)
}

fn create_temporary(parent: &Path, filename: &OsStr) -> io::Result<(PathBuf, File)> {
    for attempt in 0..TEMPORARY_FILE_ATTEMPTS {
        let path = temporary_path(parent, filename, attempt);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "could not allocate a unique temporary file",
    ))
}

fn temporary_path(parent: &Path, filename: &OsStr, attempt: u32) -> PathBuf {
    let mut temporary_name = filename.to_os_string();
    temporary_name.push(format!(".lumen-{}-{attempt}.tmp", std::process::id()));
    parent.join(temporary_name)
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
    use std::{
        fs, io,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{TEMPORARY_FILE_ATTEMPTS, parent_directory, temporary_path, write_atomic};

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new(test_name: &str) -> Self {
            let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
            let path = std::env::temp_dir().join(format!(
                "lumen-config-{test_name}-{}-{}",
                std::process::id(),
                timestamp.as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn bare_filename_uses_current_directory() {
        assert_eq!(parent_directory(Path::new("config")), Path::new("."));
    }

    #[test]
    fn atomically_replaces_contents_and_leaves_no_temporary_file() {
        let directory = TestDirectory::new("replace");
        let path = directory.0.join("config");
        fs::write(&path, b"old").unwrap();

        write_atomic(&path, b"new\r\n").unwrap();

        assert_eq!(fs::read(path).unwrap(), b"new\r\n");
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 1);
    }

    #[test]
    fn missing_parent_is_not_created() {
        let directory = TestDirectory::new("missing-parent");
        let parent = directory.0.join("missing");

        let error = write_atomic(&parent.join("config"), b"new").unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(!parent.exists());
    }

    #[cfg(unix)]
    #[test]
    fn preserves_permissions_of_existing_file() {
        use std::os::unix::fs::PermissionsExt;

        let directory = TestDirectory::new("permissions");
        let path = directory.0.join("config");
        fs::write(&path, b"old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        let permissions = fs::metadata(&path).unwrap().permissions();

        write_atomic(&path, b"new").unwrap();

        assert_eq!(fs::metadata(path).unwrap().permissions(), permissions);
    }

    #[test]
    fn retries_without_overwriting_colliding_files() {
        let directory = TestDirectory::new("retry");
        let path = directory.0.join("config");
        let collision = temporary_path(&directory.0, path.file_name().unwrap(), 0);
        fs::write(&collision, b"other writer").unwrap();

        write_atomic(&path, b"new").unwrap();

        assert_eq!(fs::read(path).unwrap(), b"new");
        assert_eq!(fs::read(collision).unwrap(), b"other writer");
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
    }

    #[test]
    fn exhausted_retries_leave_all_colliding_files_intact() {
        let directory = TestDirectory::new("exhausted");
        let path = directory.0.join("config");
        let filename = path.file_name().unwrap();
        let collisions = (0..TEMPORARY_FILE_ATTEMPTS)
            .map(|attempt| temporary_path(&directory.0, filename, attempt))
            .collect::<Vec<_>>();
        for collision in &collisions {
            fs::write(collision, b"other writer").unwrap();
        }

        let error = write_atomic(&path, b"new").unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        for collision in collisions {
            assert_eq!(fs::read(collision).unwrap(), b"other writer");
        }
        assert!(!path.exists());
    }

    #[test]
    fn failed_replacement_removes_only_the_acquired_temporary_file() {
        let directory = TestDirectory::new("failed-replacement");
        let path = directory.0.join("config");
        let collision = temporary_path(&directory.0, path.file_name().unwrap(), 0);
        fs::create_dir(&path).unwrap();
        fs::write(&collision, b"other writer").unwrap();

        assert!(write_atomic(&path, b"new").is_err());

        assert!(path.is_dir());
        assert_eq!(fs::read(collision).unwrap(), b"other writer");
        assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
    }
}
