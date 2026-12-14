use std::{
    collections::BTreeSet,
    env, fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use calendar::{Reminder, reminders_until};
use watcher::{Change, FileWatcher, WatchPath};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = env::var_os("LUMEN_CALENDAR_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").expect("HOME is not set")).join("Calendars")
        });
    let settings = env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env::var_os("HOME").expect("HOME is not set")).join(".config")
        })
        .join("lumen/calendar.yaml");
    fs::create_dir_all(&root)?;
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent)?;
    }
    let config_parent = settings.parent().filter(|parent| parent.exists());
    let mut watch_roots = vec![WatchPath {
        path: &root,
        recursive: true,
    }];
    if let Some(parent) = config_parent.filter(|parent| *parent != root) {
        watch_roots.push(WatchPath {
            path: parent,
            recursive: true,
        });
    }
    let watcher = FileWatcher::watch(&watch_roots)?;
    let mut delivered = BTreeSet::new();
    let mut reported_warnings = BTreeSet::new();
    loop {
        let now = now_seconds()?;
        let result = reminders_until(&root, &settings, now, now.saturating_add(366 * 86_400))?;
        for warning in result
            .warnings
            .iter()
            .filter(|warning| reported_warnings.insert((*warning).clone()))
        {
            eprintln!("calendar-monitor: warning: {warning}");
        }
        let reminders = result.reminders;
        let timeout = reminders
            .iter()
            .filter(|reminder| !delivered.contains(&reminder.id))
            .map(|reminder| reminder.scheduled_at.saturating_sub(now).max(0) as u64)
            .min()
            .map(Duration::from_secs)
            .unwrap_or(Duration::from_secs(60 * 60 * 24 * 366));
        match watcher.recv_timeout(timeout) {
            Ok(Change::Changed(_)) => {
                fire_due(&reminders, now_seconds()?, &mut delivered)?;
                drain_changes(&watcher)?;
                continue;
            }
            Ok(Change::Error(error)) => return Err(error.into()),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                fire_due(&reminders, now_seconds()?, &mut delivered)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn fire_due(
    reminders: &[Reminder],
    now: i64,
    delivered: &mut BTreeSet<calendar::ReminderId>,
) -> Result<(), Box<dyn std::error::Error>> {
    for reminder in reminders
        .iter()
        .filter(|reminder| reminder.scheduled_at <= now && delivered.insert(reminder.id.clone()))
    {
        notify(reminder)?;
    }
    Ok(())
}

fn drain_changes(watcher: &FileWatcher) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        match watcher.try_recv() {
            Ok(Change::Changed(_)) => continue,
            Ok(Change::Error(error)) => return Err(Box::new(error)),
            Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(()),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::BrokenPipe,
                    "filesystem watcher channel disconnected",
                )
                .into());
            }
        }
    }
}

fn now_seconds() -> Result<i64, std::time::SystemTimeError> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() as i64)
}

fn notify(reminder: &Reminder) -> Result<(), notify_rust::error::Error> {
    notify_rust::Notification::new()
        .summary(&reminder.title)
        .body(&format!(
            "{} · {}",
            reminder.calendar_name, reminder.time_context
        ))
        .show()?;
    Ok(())
}
