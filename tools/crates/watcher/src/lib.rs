use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::mpsc,
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};

use notify::{
    EventKind, RecommendedWatcher, RecursiveMode, Watcher,
    event::{AccessKind, AccessMode},
};

#[derive(Debug)]
pub enum Change {
    Changed(Vec<PathBuf>),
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
    pending: Arc<Mutex<Pending>>,
    changed: Arc<Condvar>,
}

impl FileWatcher {
    pub fn watch(paths: &[WatchPath<'_>]) -> notify::Result<Self> {
        let pending = Arc::new(Mutex::new(Pending::default()));
        let callback_pending = Arc::clone(&pending);
        let roots: Vec<_> = paths.iter().map(|p| p.path.to_owned()).collect();
        let changed = Arc::new(Condvar::new());
        let callback_changed = Arc::clone(&changed);
        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let mut pending = callback_pending.lock().expect("watch event lock poisoned");
                match result {
                    Ok(event) => {
                        if let Some(paths) =
                            changed_paths(event.need_rescan(), event.kind, event.paths, &roots)
                        {
                            pending.paths.extend(paths);
                        } else {
                            return;
                        }
                    }
                    Err(error) => pending.error = Some(error),
                }
                callback_changed.notify_one();
            })?;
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
            pending,
            changed,
        })
    }

    pub fn recv_timeout(&self, timeout: Duration) -> Result<Change, mpsc::RecvTimeoutError> {
        let pending = self.pending.lock().expect("watch error lock poisoned");
        let (mut pending, result) = self
            .changed
            .wait_timeout_while(pending, timeout, |pending| !pending.has_change())
            .expect("watch error lock poisoned");
        if result.timed_out() && !pending.has_change() {
            return Err(mpsc::RecvTimeoutError::Timeout);
        }
        Ok(pending.take_change())
    }

    pub fn try_recv(&self) -> Result<Change, mpsc::TryRecvError> {
        let mut pending = self.pending.lock().expect("watch error lock poisoned");
        if !pending.has_change() {
            return Err(mpsc::TryRecvError::Empty);
        }
        Ok(pending.take_change())
    }
}

impl Pending {
    fn has_change(&self) -> bool {
        self.error.is_some() || !self.paths.is_empty()
    }

    fn take_change(&mut self) -> Change {
        let paths = std::mem::take(&mut self.paths);
        match self.error.take() {
            Some(error) => Change::Error(error),
            None => Change::Changed(paths.into_iter().collect()),
        }
    }
}

fn changed_paths(
    need_rescan: bool,
    kind: EventKind,
    paths: Vec<PathBuf>,
    roots: &[PathBuf],
) -> Option<Vec<PathBuf>> {
    if !need_rescan
        && matches!(kind, EventKind::Access(access) if access != AccessKind::Close(AccessMode::Write))
    {
        return None;
    }
    Some(if need_rescan || paths.is_empty() {
        roots.to_vec()
    } else {
        paths
    })
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{Duration, SystemTime, UNIX_EPOCH},
    };

    use super::{Change, FileWatcher, Pending, WatchPath, changed_paths};
    use notify::{
        EventKind,
        event::{AccessKind, AccessMode},
    };

    #[test]
    fn access_reads_are_ignored_before_empty_paths_expand_to_roots() {
        let roots = vec![PathBuf::from("/calendar")];
        assert_eq!(
            changed_paths(
                false,
                EventKind::Access(AccessKind::Read),
                Vec::new(),
                &roots
            ),
            None
        );
    }

    #[test]
    fn write_close_without_paths_invalidates_the_roots() {
        let roots = vec![PathBuf::from("/calendar")];
        assert_eq!(
            changed_paths(
                false,
                EventKind::Access(AccessKind::Close(AccessMode::Write)),
                Vec::new(),
                &roots,
            ),
            Some(roots)
        );
    }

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
