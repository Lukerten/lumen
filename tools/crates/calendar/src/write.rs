use std::{
    fs::{File, OpenOptions},
    io,
    path::Path,
};

use fs4::{FileExt, TryLockError};

pub(crate) use config::write_atomic;

#[derive(Debug)]
pub(crate) struct AdvisoryFileLock {
    _file: File,
}

impl AdvisoryFileLock {
    pub(crate) fn acquire(path: &Path) -> io::Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;

        match FileExt::try_lock(&file) {
            Ok(()) => Ok(Self { _file: file }),
            Err(TryLockError::WouldBlock) => Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "another operation holds this file lock",
            )),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, time::SystemTime};

    use super::AdvisoryFileLock;

    #[test]
    fn advisory_lock_is_released_when_guard_is_dropped() {
        let directory = std::env::temp_dir().join(format!(
            "lumen-calendar-lock-{}-{:?}",
            std::process::id(),
            SystemTime::now()
        ));
        fs::create_dir(&directory).unwrap();
        let path = directory.join("calendar.lock");
        fs::write(&path, b"left by a previous process").unwrap();

        let first = AdvisoryFileLock::acquire(&path).unwrap();
        let error = AdvisoryFileLock::acquire(&path).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock);

        drop(first);
        let second = AdvisoryFileLock::acquire(&path).unwrap();
        drop(second);
        fs::remove_dir_all(directory).unwrap();
    }
}
