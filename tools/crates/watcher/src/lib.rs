use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    time::Duration,
};

use notify::{
    EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{AccessKind, AccessMode},
};

#[derive(Debug)]
pub enum Change {
    Changed(Vec<PathBuf>),
    /// Events may have been lost: consumers must rescan every watched path.
    /// Paths queued before the error are dropped because the rescan covers them.
    Error(notify::Error),
}

pub struct WatchPath<'a> {
    pub path: &'a Path,
    pub recursive: bool,
}

#[derive(Default)]
struct Pending {
    paths: BTreeSet<PathBuf>,
    error: Option<notify::Error>,
}

pub struct FileWatcher {
    _watcher: RecommendedWatcher,
    events: Receiver<()>,
    pending: Arc<Mutex<Pending>>,
}

impl FileWatcher {
    pub fn watch(paths: &[WatchPath<'_>]) -> notify::Result<Self> {
        let (sender, events) = mpsc::sync_channel(1);
        let pending = Arc::new(Mutex::new(Pending::default()));
        let callback_pending = Arc::clone(&pending);
        let roots: Vec<_> = paths.iter().map(|p| p.path.to_owned()).collect();
        let mut watcher = notify::recommended_watcher(
            move |result: notify::Result<notify::Event>| match result {
                Ok(mut event) => {
                    if event.need_rescan() || event.paths.is_empty() {
                        event.paths.clone_from(&roots);
                    } else if let EventKind::Access(kind) = event.kind {
                        // Reading a watched file must not invalidate the reader's own cache.
                        if kind != AccessKind::Close(AccessMode::Write) {
                            return;
                        }
                    }
                    callback_pending
                        .lock()
                        .expect("watch event lock poisoned")
                        .paths
                        .extend(event.paths);
                    signal_change(&sender);
                }
                Err(error) => {
                    callback_pending
                        .lock()
                        .expect("watch event lock poisoned")
                        .error = Some(error);
                    signal_change(&sender);
                }
            },
        )?;
        for path in paths {
            watcher.watch(
                path.path,
                if path.recursive {
                    RecursiveMode::Recursive
                } else {
                    RecursiveMode::NonRecursive
                },
            )?;
        }
        Ok(Self {
            _watcher: watcher,
            events,
            pending,
        })
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Change, mpsc::RecvTimeoutError> {
        self.events.recv_timeout(timeout)?;
        Ok(self.take_change())
    }

    pub fn try_recv(&self) -> Result<Change, mpsc::TryRecvError> {
        self.events.try_recv()?;
        Ok(self.take_change())
    }

    fn take_change(&self) -> Change {
        self.pending
            .lock()
            .expect("watch error lock poisoned")
            .take_change()
    }
}

impl Pending {
    fn take_change(&mut self) -> Change {
        let paths = std::mem::take(&mut self.paths);
        match self.error.take() {
            Some(error) => Change::Error(error),
            None => Change::Changed(paths.into_iter().collect()),
        }
    }
}

fn signal_change(sender: &SyncSender<()>) {
    let _ = sender.try_send(());
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use super::{Change, FileWatcher, Pending, WatchPath};

    #[test]
    fn an_error_supersedes_and_clears_queued_paths() {
        let mut pending = Pending::default();
        pending.paths.insert(PathBuf::from("/queued.ics"));
        pending.error = Some(notify::Error::generic("lost events"));

        assert!(matches!(pending.take_change(), Change::Error(_)));
        assert!(pending.paths.is_empty());
        assert!(matches!(pending.take_change(), Change::Changed(paths) if paths.is_empty()));
    }

    #[test]
    fn reads_do_not_trigger_a_refresh() {
        let directory = temp_directory();
        fs::create_dir_all(&directory).unwrap();
        let file = directory.join("event.ics");
        fs::write(&file, "calendar").unwrap();
        let watcher = FileWatcher::watch(&[WatchPath {
            path: &directory,
            recursive: true,
        }])
        .unwrap();
        fs::read(&file).unwrap();
        assert!(matches!(
            watcher.recv_timeout(Duration::from_millis(250)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        ));
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reports_file_creation_beneath_watched_directory() {
        let directory = temp_directory();
        fs::create_dir_all(&directory).unwrap();
        let watcher = FileWatcher::watch(&[WatchPath {
            path: &directory,
            recursive: true,
        }])
        .unwrap();
        let file = directory.join("event.ics");
        fs::write(&file, "calendar").unwrap();
        let Change::Changed(paths) = watcher.recv_timeout(Duration::from_secs(3)).unwrap() else {
            panic!("expected a filesystem change")
        };
        assert!(paths.contains(&file));
        fs::remove_dir_all(directory).unwrap();
    }

    fn temp_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lumen-watcher-{}-{nonce}", std::process::id()))
    }
}
