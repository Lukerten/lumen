use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use calendar::{
    Calendar, CalendarPaths, Reminder, ReminderId, collect_direct_ics_files, file_reminders,
    load_calendars,
};
use watcher::{Change, FileWatcher, WatchPath};

const DAY: i64 = 86_400;
const RELOAD_RETRY: Duration = Duration::from_secs(30);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let CalendarPaths {
        root,
        config: settings,
    } = CalendarPaths::from_env()?;
    fs::create_dir_all(&root)?;
    if let Some(parent) = settings.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut watch_roots = vec![WatchPath {
        path: &root,
        recursive: true,
    }];
    if let Some(parent) = settings.parent().filter(|parent| *parent != root) {
        watch_roots.push(WatchPath {
            path: parent,
            recursive: false,
        });
    }
    let watcher = FileWatcher::watch(&watch_roots)?;
    let mut from = now_seconds()?;
    let mut delivered = BTreeMap::new();
    let mut schedule = Schedule::stale(from);
    schedule.reload(&root, &settings, from);
    loop {
        let now = now_seconds()?;
        let next = deliver_due(&schedule, now, &mut delivered);
        if now >= schedule.until && !schedule.stale {
            from = schedule.until;
            schedule.reload(&root, &settings, from);
            if !schedule.stale {
                continue;
            }
        }
        if !schedule.stale {
            from = now;
        }
        delivered.retain(|_, time| *time >= from);
        schedule.files.retain(|_, items| {
            items.retain(|r| r.scheduled_at > now);
            !items.is_empty()
        });
        let wait = Duration::from_secs((next - now_seconds()?).max(0) as u64);
        let wait = if schedule.stale {
            wait.min(RELOAD_RETRY)
        } else {
            wait
        };
        let batch = batch(&watcher, wait)?;
        if !schedule.stale {
            from = batch.started.min(next).max(now);
        }
        if batch.rescan {
            schedule.stale = true;
        } else {
            schedule.apply_changes(batch.paths, &root, &settings, from);
        }
        if schedule.stale {
            schedule.reload(&root, &settings, from);
        }
    }
}

/// Delivers reminders that are due and returns the earliest pending wake-up time.
fn deliver_due(schedule: &Schedule, now: i64, delivered: &mut BTreeMap<ReminderId, i64>) -> i64 {
    let mut next = schedule.until;
    for reminder in schedule.files.values().flatten() {
        if reminder.scheduled_at > now {
            next = next.min(reminder.scheduled_at);
        } else if delivered
            .insert(reminder.id.clone(), reminder.scheduled_at)
            .is_none()
            && let Err(error) = notify(reminder)
        {
            eprintln!(
                "calendard: could not show reminder {:?}: {error}",
                reminder.title
            );
        }
    }
    next
}

struct Schedule {
    calendars: Vec<Calendar>,
    files: BTreeMap<PathBuf, Vec<Reminder>>,
    until: i64,
    /// Set when changes could not be applied; the next wake-up does a full reload.
    stale: bool,
}

impl Schedule {
    fn stale(from: i64) -> Self {
        Self {
            calendars: Vec::new(),
            files: BTreeMap::new(),
            until: from + DAY,
            stale: true,
        }
    }

    /// Replaces the schedule, or keeps the current one marked stale when loading fails.
    fn reload(&mut self, root: &Path, settings: &Path, from: i64) {
        match Self::load(root, settings, from) {
            Ok(schedule) => *self = schedule,
            Err(error) => {
                eprintln!("calendard: could not load calendars, retrying: {error}");
                self.stale = true;
            }
        }
    }

    fn load(root: &Path, settings: &Path, from: i64) -> std::io::Result<Self> {
        let discovery = load_calendars(root, settings)?;
        for warning in discovery.warnings {
            eprintln!("calendard: warning: {warning}");
        }
        let until = from + DAY;
        let mut files = BTreeMap::new();
        for calendar in discovery.calendars.iter().filter(|c| c.visible) {
            for path in collect_direct_ics_files(calendar.path())? {
                load_file(&mut files, calendar, path, from, until);
            }
        }
        Ok(Self {
            calendars: discovery.calendars,
            files,
            until,
            stale: false,
        })
    }

    /// Reloads single event files in place; anything else marks the schedule stale.
    fn apply_changes(&mut self, paths: BTreeSet<PathBuf>, root: &Path, settings: &Path, from: i64) {
        for path in paths {
            if path == settings
                || Some(path.as_path()) == settings.parent()
                || (path.starts_with(root)
                    && (path == root
                        || path.is_dir()
                        || path.ends_with("displayname")
                        || self.calendars.iter().any(|c| c.path().starts_with(&path))))
            {
                self.stale = true;
                return;
            }
            if !path.starts_with(root)
                || !path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("ics"))
            {
                continue;
            }
            let Some(calendar) = self
                .calendars
                .iter()
                .find(|c| Some(c.path()) == path.parent())
            else {
                self.stale = true;
                return;
            };
            self.files.remove(&path);
            if calendar.visible && path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                load_file(&mut self.files, calendar, path, from, self.until);
            }
        }
    }
}

fn load_file(
    files: &mut BTreeMap<PathBuf, Vec<Reminder>>,
    calendar: &Calendar,
    path: PathBuf,
    from: i64,
    until: i64,
) {
    let result = file_reminders(calendar, &path, from, until);
    for warning in result.warnings {
        eprintln!("calendard: warning: {warning}");
    }
    if !result.reminders.is_empty() {
        files.insert(path, result.reminders);
    }
}

struct Batch {
    paths: BTreeSet<PathBuf>,
    started: i64,
    rescan: bool,
}

fn batch(watcher: &FileWatcher, timeout: Duration) -> Result<Batch, Box<dyn std::error::Error>> {
    let mut result = Batch {
        paths: BTreeSet::new(),
        started: 0,
        rescan: false,
    };
    let deadline = Instant::now() + timeout;
    let mut limit = deadline;
    let mut wait = timeout;
    while !wait.is_zero() {
        match watcher.recv_timeout(wait) {
            Ok(Change::Changed(changed)) => {
                if result.paths.is_empty() {
                    result.started = now_seconds()?;
                    limit = deadline.min(Instant::now() + Duration::from_secs(2));
                }
                result.paths.extend(changed);
                wait =
                    Duration::from_millis(500).min(limit.saturating_duration_since(Instant::now()));
            }
            Ok(Change::Error(error)) => {
                eprintln!("calendard: watch error, rescanning calendars: {error}");
                if result.paths.is_empty() {
                    result.started = now_seconds()?;
                }
                result.rescan = true;
                break;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(result)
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
