use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use ical::{alarm::IcalAlarms, recur::IcalRecurDateTime, tree::cst::IcalCst, tz::IcalTz};

use crate::{
    Calendar, Date, load_calendars,
    series::{Series, has_alarms, series_in},
    source::{collect_direct_ics_files, local_datetime, property_true},
};

mod time;

use self::time::*;

const FALLBACK_SECONDS: i64 = 60 * 60;
const EVENT_RANGE_PADDING: i64 = 2 * 86_400;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct ReminderId {
    calendar_id: String,
    uid: String,
    occurrence: Option<IcalRecurDateTime>,
    alarm: Option<usize>,
    repeat: u32,
    scheduled_at: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reminder {
    pub id: ReminderId,
    pub title: String,
    pub calendar_name: String,
    pub scheduled_at: i64,
    pub time_context: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReminderQueryResult {
    pub reminders: Vec<Reminder>,
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct ReminderSchedule {
    calendars: Vec<Calendar>,
    files: BTreeMap<PathBuf, Vec<Reminder>>,
    until: i64,
}

impl ReminderSchedule {
    pub fn load(
        root: &Path,
        settings: &Path,
        from: i64,
    ) -> Result<(Self, Vec<String>), std::io::Error> {
        let discovery = load_calendars(root, settings)?;
        let until = from.saturating_add(86_400);
        let mut schedule = Self {
            calendars: discovery.calendars,
            files: BTreeMap::new(),
            until,
        };
        let mut warnings = discovery.warnings;
        for calendar in schedule
            .calendars
            .iter()
            .filter(|calendar| calendar.visible)
        {
            for path in collect_direct_ics_files(calendar.path())? {
                Self::load_file(
                    &mut schedule.files,
                    until,
                    calendar,
                    path,
                    from,
                    &mut warnings,
                );
            }
        }
        Ok((schedule, warnings))
    }

    pub fn until(&self) -> i64 {
        self.until
    }

    pub fn reminders(&self) -> impl Iterator<Item = &Reminder> {
        self.files.values().flatten()
    }

    pub fn retain_after(&mut self, now: i64) {
        self.files.retain(|_, items| {
            items.retain(|reminder| reminder.scheduled_at > now);
            !items.is_empty()
        });
    }

    pub fn apply_changes(
        &mut self,
        paths: BTreeSet<PathBuf>,
        root: &Path,
        settings: &Path,
        from: i64,
    ) -> (bool, Vec<String>) {
        let mut warnings = Vec::new();
        for path in paths {
            if path == settings
                || Some(path.as_path()) == settings.parent()
                || (path.starts_with(root)
                    && (path == root
                        || path.is_dir()
                        || path.ends_with("displayname")
                        || self
                            .calendars
                            .iter()
                            .any(|calendar| calendar.path().starts_with(&path))))
            {
                return (true, warnings);
            }
            if !path.starts_with(root)
                || !path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
            {
                continue;
            }
            let Some(calendar) = self
                .calendars
                .iter()
                .find(|calendar| Some(calendar.path()) == path.parent())
            else {
                return (true, warnings);
            };
            self.files.remove(&path);
            if calendar.visible
                && path
                    .symlink_metadata()
                    .is_ok_and(|metadata| metadata.is_file())
            {
                Self::load_file(
                    &mut self.files,
                    self.until,
                    calendar,
                    path,
                    from,
                    &mut warnings,
                );
            }
        }
        (false, warnings)
    }

    fn load_file(
        files: &mut BTreeMap<PathBuf, Vec<Reminder>>,
        until: i64,
        calendar: &Calendar,
        path: PathBuf,
        from: i64,
        warnings: &mut Vec<String>,
    ) {
        let result = file_reminders(calendar, &path, from, until);
        warnings.extend(result.warnings);
        if !result.reminders.is_empty() {
            files.insert(path, result.reminders);
        }
    }
}

pub fn reminders_until(
    calendars: &[Calendar],
    now: i64,
    until: i64,
) -> Result<ReminderQueryResult, std::io::Error> {
    let mut result = ReminderQueryResult::default();
    for calendar in calendars.iter().filter(|calendar| calendar.visible) {
        collect_calendar_reminders(calendar, now, until, &mut result)?;
    }

    result.reminders.sort_by(|left, right| {
        left.scheduled_at
            .cmp(&right.scheduled_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    result.reminders.dedup_by(|left, right| left.id == right.id);
    result.warnings.sort();
    result.warnings.dedup();
    Ok(result)
}

fn collect_calendar_reminders(
    calendar: &Calendar,
    now: i64,
    until: i64,
    result: &mut ReminderQueryResult,
) -> Result<(), std::io::Error> {
    for path in collect_direct_ics_files(calendar.path())? {
        collect_file(calendar, &path, now, until, result);
    }
    Ok(())
}

pub fn file_reminders(
    calendar: &Calendar,
    path: &Path,
    now: i64,
    until: i64,
) -> ReminderQueryResult {
    let mut result = ReminderQueryResult::default();
    collect_file(calendar, path, now, until, &mut result);
    result
}

fn collect_file(
    calendar: &Calendar,
    path: &Path,
    now: i64,
    until: i64,
    result: &mut ReminderQueryResult,
) {
    let contents = match fs::read(path) {
        Ok(contents) => contents,
        Err(error) => {
            result.warnings.push(format!("{}: {error}", path.display()));
            return;
        }
    };
    for parsed in IcalCst::parse_many(&contents) {
        match parsed {
            Ok(parsed) => {
                let decoded = parsed.decode();
                collect_component_reminders(
                    &decoded.components,
                    path,
                    calendar,
                    now,
                    until,
                    result,
                );
            }
            Err(error) => result.warnings.push(format!("{}: {error}", path.display())),
        }
    }
}

fn collect_component_reminders(
    components: &[ical::component::IcalComponent<'_>],
    path: &Path,
    calendar: &Calendar,
    now: i64,
    until: i64,
    result: &mut ReminderQueryResult,
) {
    let zones = IcalTz::of_components(components);
    let mut series_warnings = Vec::new();
    let series = series_in(components, &zones, &mut series_warnings);
    result.warnings.extend(
        series_warnings
            .into_iter()
            .map(|warning| format!("{}: {warning}", path.display())),
    );
    for series in series {
        let alarms = IcalAlarms::of_uid(components, series.uid, &zones);
        for problem in alarms.problems() {
            result.warnings.push(format!(
                "{}: VALARM {} for UID {}: {:?}",
                path.display(),
                problem.alarm + 1,
                series.uid,
                problem.kind
            ));
        }

        for firing in alarms.firings(now, until, None) {
            if firing.occurrence.is_some_and(|id| {
                series
                    .override_for(id)
                    .is_some_and(|item| item.cancelled || item.no_reminder)
            }) {
                continue;
            }
            if firing.over.is_some_and(|id| {
                series
                    .overrides
                    .iter()
                    .any(|item| item.recurrence.id == id && (item.cancelled || item.no_reminder))
            }) {
                continue;
            }

            let alarm_owner = firing.over.and_then(|id| {
                series
                    .overrides
                    .iter()
                    .find(|item| item.recurrence.id == id)
            });
            let occurrence_override = firing.occurrence.and_then(|id| series.override_for(id));
            let event_title = series.title_for(occurrence_override.or(alarm_owner));
            let context_component = occurrence_override
                .map(|item| item.component)
                .or_else(|| alarm_owner.map(|item| item.component))
                .unwrap_or(series.master);
            let time_context = context_for(context_component, firing.occurrence);

            result.reminders.push(Reminder {
                id: ReminderId {
                    calendar_id: calendar.id.clone(),
                    uid: series.uid.to_owned(),
                    occurrence: firing.occurrence,
                    alarm: Some(firing.alarm),
                    repeat: firing.repeat,
                    scheduled_at: firing.instant,
                },
                title: event_title.to_owned(),
                calendar_name: calendar.display_name.clone(),
                scheduled_at: firing.instant,
                time_context,
            });
        }

        if has_alarms(series.master) || property_true(series.master, "X-LUMEN-NO-REMINDER") {
            continue;
        }

        collect_fallback_reminders(&series, &zones, calendar, now, until, result);
    }
}

fn collect_fallback_reminders(
    series: &Series<'_>,
    zones: &[IcalTz],
    calendar: &Calendar,
    now: i64,
    until: i64,
    result: &mut ReminderQueryResult,
) {
    let from = now
        .saturating_add(FALLBACK_SECONDS)
        .saturating_sub(EVENT_RANGE_PADDING);
    let through = until
        .saturating_add(FALLBACK_SECONDS)
        .saturating_add(EVENT_RANGE_PADDING);
    for resolved in series.occurrences(from, through) {
        let occurrence = resolved.occurrence;
        if resolved.cancelled() || resolved.has_alarms() || resolved.no_reminder() {
            continue;
        }
        let zone = resolved.zone(zones);
        let local_start = local_datetime(occurrence.start, zone);
        let start = if occurrence.date {
            match all_day_midnight(Date::from_civil(local_start)) {
                Ok(start) => start,
                Err(error) => {
                    result.warnings.push(format!(
                        "{}: cannot resolve all-day reminder for UID {}: {error}",
                        calendar.id, series.uid
                    ));
                    continue;
                }
            }
        } else {
            occurrence.start
        };
        let scheduled_at = start.saturating_sub(FALLBACK_SECONDS);
        if scheduled_at < now || scheduled_at >= until {
            continue;
        }

        let event_title = resolved.title();
        result.reminders.push(Reminder {
            id: ReminderId {
                calendar_id: calendar.id.clone(),
                uid: series.uid.to_owned(),
                occurrence: series.recurring.then_some(occurrence.id),
                alarm: None,
                repeat: 0,
                scheduled_at,
            },
            title: event_title.to_owned(),
            calendar_name: calendar.display_name.clone(),
            scheduled_at,
            time_context: local_context(local_start, occurrence.date),
        });
    }
}
