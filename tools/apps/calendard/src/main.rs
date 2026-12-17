use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use calendar::{
    Calendar, Reminder, apply_preferences, collect_direct_ics_files, discover_calendars,
    file_reminders,
};
use watcher::{Change, FileWatcher, WatchPath};

const DAY: i64 = 86_400;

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
            recursive: false,
        });
    }
    let watcher = FileWatcher::watch(&watch_roots)?;
    let mut from = now_seconds()?;
    let mut delivered = BTreeMap::new();
    let mut schedule = Schedule::load(&root, &settings, from)?;
    loop {
        let now = now_seconds()?;
        let mut next = schedule.until;
        for reminder in schedule.files.values().flatten() {
            if reminder.scheduled_at > now {
                next = next.min(reminder.scheduled_at);
            } else if delivered
                .insert(reminder.id.clone(), reminder.scheduled_at)
                .is_none()
            {
                notify(reminder)?;
            }
        }
        if now >= schedule.until {
            from = schedule.until;
            schedule = Schedule::load(&root, &settings, from)?;
            delivered.clear();
            continue;
        }
        from = now;
        delivered.retain(|_, time| *time >= from);
        schedule.files.retain(|_, items| {
            items.retain(|r| r.scheduled_at > now);
            !items.is_empty()
        });
        let timeout = Duration::from_secs((next - now_seconds()?).max(0) as u64);
        let (changes, started) = batch(&watcher, timeout)?;
        from = started.min(next).max(now);
        for path in changes {
            if path == settings
                || Some(path.as_path()) == settings.parent()
                || (path.starts_with(&root)
                    && (path == root
                        || path.is_dir()
                        || path.ends_with("displayname")
                        || schedule
                            .calendars
                            .iter()
                            .any(|c| c.path().starts_with(&path))))
            {
                schedule = Schedule::load(&root, &settings, from)?;
                break;
            }
            if path.starts_with(&root)
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("ics"))
            {
                let Some(calendar) = schedule
                    .calendars
                    .iter()
                    .find(|c| Some(c.path()) == path.parent())
                else {
                    schedule = Schedule::load(&root, &settings, from)?;
                    break;
                };
                schedule.files.remove(&path);
                if calendar.visible && path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                    load_file(&mut schedule.files, calendar, path, from, schedule.until);
                }
            }
        }
    }
}

struct Schedule {
    calendars: Vec<Calendar>,
    files: BTreeMap<PathBuf, Vec<Reminder>>,
    until: i64,
}

impl Schedule {
    fn load(root: &Path, settings: &Path, from: i64) -> std::io::Result<Self> {
        let mut discovery = discover_calendars(root)?;
        discovery
            .warnings
            .extend(apply_preferences(&mut discovery.calendars, settings)?);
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
        })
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

fn batch(
    watcher: &FileWatcher,
    timeout: Duration,
) -> Result<(BTreeSet<PathBuf>, i64), Box<dyn std::error::Error>> {
    let mut started = 0;
    let deadline = Instant::now() + timeout;
    let mut limit = deadline;
    let mut paths = BTreeSet::new();
    let mut wait = timeout;
    while !wait.is_zero() {
        match watcher.recv_timeout(wait) {
            Ok(Change::Changed(changed)) => {
                if paths.is_empty() {
                    started = now_seconds()?;
                    limit = deadline.min(Instant::now() + Duration::from_secs(2));
                }
                paths.extend(changed);
                wait =
                    Duration::from_millis(500).min(limit.saturating_duration_since(Instant::now()));
            }
            Ok(Change::Error(error)) => return Err(Box::new(error)),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok((paths, started))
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
