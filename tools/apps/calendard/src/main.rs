use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use calendar::{CalendarPaths, Reminder, ReminderId, ReminderSchedule};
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
        schedule.retain_after(now);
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

fn deliver_due(schedule: &Schedule, now: i64, delivered: &mut BTreeMap<ReminderId, i64>) -> i64 {
    let mut next = schedule.until;
    for reminder in schedule.reminders() {
        if reminder.scheduled_at > now {
            next = next.min(reminder.scheduled_at);
        } else if !deliver_once(reminder, delivered, notify) {
            next = next.min(now.saturating_add(RELOAD_RETRY.as_secs() as i64));
        }
    }
    next
}

fn deliver_once<E: std::fmt::Display>(
    reminder: &Reminder,
    delivered: &mut BTreeMap<ReminderId, i64>,
    show: impl FnOnce(&Reminder) -> Result<(), E>,
) -> bool {
    if delivered.contains_key(&reminder.id) {
        return true;
    }
    match record_delivery(
        reminder.id.clone(),
        reminder.scheduled_at,
        delivered,
        || show(reminder),
    ) {
        Ok(()) => true,
        Err(error) => {
            eprintln!(
                "calendard: could not show reminder {:?}: {error}",
                reminder.title
            );
            false
        }
    }
}

fn record_delivery<E, I: Ord>(
    id: I,
    scheduled_at: i64,
    delivered: &mut BTreeMap<I, i64>,
    show: impl FnOnce() -> Result<(), E>,
) -> Result<(), E> {
    show()?;
    delivered.insert(id, scheduled_at);
    Ok(())
}

struct Schedule {
    current: Option<ReminderSchedule>,
    until: i64,
    stale: bool,
}

impl Schedule {
    fn stale(from: i64) -> Self {
        Self {
            current: None,
            until: from + DAY,
            stale: true,
        }
    }

    fn reload(&mut self, root: &Path, settings: &Path, from: i64) {
        match ReminderSchedule::load(root, settings, from) {
            Ok((schedule, warnings)) => {
                for warning in warnings {
                    eprintln!("calendard: warning: {warning}");
                }
                self.until = schedule.until();
                self.current = Some(schedule);
                self.stale = false;
            }
            Err(error) => {
                eprintln!("calendard: could not load calendars, retrying: {error}");
                self.stale = true;
            }
        }
    }

    fn reminders(&self) -> impl Iterator<Item = &Reminder> {
        self.current.iter().flat_map(ReminderSchedule::reminders)
    }

    fn apply_changes(&mut self, paths: BTreeSet<PathBuf>, root: &Path, settings: &Path, from: i64) {
        if let Some(current) = &mut self.current {
            let (stale, warnings) = current.apply_changes(paths, root, settings, from);
            for warning in warnings {
                eprintln!("calendard: warning: {warning}");
            }
            self.stale = stale;
        } else {
            self.stale = true;
        }
    }

    fn retain_after(&mut self, now: i64) {
        if let Some(current) = &mut self.current {
            current.retain_after(now);
        }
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

#[cfg(test)]
mod tests {
    use super::record_delivery;
    use std::collections::BTreeMap;

    #[test]
    fn failed_notification_is_not_marked_delivered_and_can_retry() {
        let mut delivered = BTreeMap::new();
        let id = "work/event".to_owned();
        assert!(record_delivery(id.clone(), 42, &mut delivered, || Err("unavailable")).is_err());
        assert!(!delivered.contains_key(&id));

        assert!(record_delivery(id.clone(), 42, &mut delivered, || Ok::<(), &str>(())).is_ok());
        assert_eq!(delivered.get(&id), Some(&42));
    }
}
