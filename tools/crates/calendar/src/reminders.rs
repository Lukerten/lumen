use std::{collections::BTreeSet, fs, path::Path};

use ical::{
    alarm::IcalAlarms,
    param::IcalParam,
    recur::{IcalRecurDateTime, instant::IcalRecurTimeline, set::IcalRecurOverride},
    tree::cst::IcalCst,
    tz::IcalTz,
};

use crate::{
    Calendar, Date, apply_preferences, discover_calendars,
    source::{collect_direct_ics_files, property_text, property_true},
};

#[path = "reminders/time.rs"]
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

pub fn reminders_until(
    root: &Path,
    config: &Path,
    now: i64,
    until: i64,
) -> Result<ReminderQueryResult, std::io::Error> {
    let mut discovery = discover_calendars(root)?;
    discovery
        .warnings
        .extend(apply_preferences(&mut discovery.calendars, config)?);

    let mut result = ReminderQueryResult {
        warnings: discovery.warnings,
        ..ReminderQueryResult::default()
    };
    for calendar in discovery
        .calendars
        .iter()
        .filter(|calendar| calendar.visible)
    {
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
    let series = components
        .iter()
        .filter(|component| &*component.name == "VEVENT")
        .filter_map(|component| property_text(component, "UID").map(|uid| (uid, component)))
        .filter(|(_, component)| property_text(component, "RECURRENCE-ID").is_none())
        .collect::<Vec<_>>();
    let uids = series
        .iter()
        .map(|(uid, _)| (*uid).to_owned())
        .collect::<BTreeSet<_>>();

    for uid in uids {
        let Some((_, master)) = series
            .iter()
            .find(|(candidate, _)| *candidate == uid.as_str())
        else {
            continue;
        };
        if is_cancelled(master) {
            continue;
        }

        let timeline = IcalRecurTimeline::of_uid(components, &uid, &zones);
        let overrides = overrides_for(components, &uid, &timeline, &zones);
        let title = property_text(master, "SUMMARY")
            .unwrap_or("(untitled event)")
            .to_owned();
        let alarms = IcalAlarms::of_uid(components, &uid, &zones);
        for problem in alarms.problems() {
            result.warnings.push(format!(
                "{}: VALARM {} for UID {}: {:?}",
                path.display(),
                problem.alarm + 1,
                uid,
                problem.kind
            ));
        }

        for firing in alarms.firings(now, until, None) {
            if firing.occurrence.is_some_and(|id| {
                selected_override(&overrides, id)
                    .is_some_and(|item| item.cancelled || item.no_reminder)
            }) {
                continue;
            }
            if firing.over.is_some_and(|id| {
                overrides
                    .iter()
                    .any(|item| item.recurrence.id == id && (item.cancelled || item.no_reminder))
            }) {
                continue;
            }

            let alarm_owner = firing
                .over
                .and_then(|id| overrides.iter().find(|item| item.recurrence.id == id));
            let occurrence_override = firing
                .occurrence
                .and_then(|id| selected_override(&overrides, id));
            let event_title = occurrence_override
                .and_then(|item| item.title.as_deref())
                .or_else(|| alarm_owner.and_then(|item| item.title.as_deref()))
                .unwrap_or(&title);
            let context_component = firing
                .occurrence
                .and_then(|id| overrides.iter().find(|item| item.recurrence.id == id))
                .map(|item| item.component)
                .or_else(|| alarm_owner.map(|item| item.component))
                .unwrap_or(master);
            let time_context = context_for(context_component, firing.occurrence);

            result.reminders.push(Reminder {
                id: ReminderId {
                    calendar_id: calendar.id.clone(),
                    uid: uid.clone(),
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

        if has_alarms(master) {
            continue;
        }
        if property_true(master, "X-LUMEN-NO-REMINDER") {
            continue;
        }

        collect_fallback_reminders(
            &uid, master, &title, &timeline, &overrides, &zones, calendar, now, until, result,
        );
    }
}

struct EventOverride<'a> {
    recurrence: IcalRecurOverride,
    component: &'a ical::component::IcalComponent<'a>,
    title: Option<String>,
    cancelled: bool,
    has_alarms: bool,
    no_reminder: bool,
}

fn overrides_for<'a>(
    components: &'a [ical::component::IcalComponent<'a>],
    uid: &str,
    timeline: &IcalRecurTimeline,
    zones: &[IcalTz],
) -> Vec<EventOverride<'a>> {
    components
        .iter()
        .filter(|component| {
            &*component.name == "VEVENT" && property_text(component, "UID") == Some(uid)
        })
        .filter_map(|component| {
            let recurrence =
                IcalRecurOverride::of_component(component, &timeline.set().zone, zones)?;
            Some(EventOverride {
                recurrence,
                component,
                title: property_text(component, "SUMMARY").map(str::to_owned),
                cancelled: is_cancelled(component),
                has_alarms: has_alarms(component),
                no_reminder: property_true(component, "X-LUMEN-NO-REMINDER"),
            })
        })
        .collect()
}

fn selected_override<'a>(
    overrides: &'a [EventOverride<'a>],
    occurrence: IcalRecurDateTime,
) -> Option<&'a EventOverride<'a>> {
    overrides
        .iter()
        .find(|item| item.recurrence.id == occurrence)
        .or_else(|| {
            overrides
                .iter()
                .filter(|item| item.recurrence.this_and_future && item.recurrence.id < occurrence)
                .max_by_key(|item| item.recurrence.id)
        })
}

#[allow(clippy::too_many_arguments)]
fn collect_fallback_reminders(
    uid: &str,
    master: &ical::component::IcalComponent<'_>,
    title: &str,
    timeline: &IcalRecurTimeline,
    overrides: &[EventOverride<'_>],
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
    let master_timezone = timezone_id(master);
    let recurring = master
        .props
        .iter()
        .any(|property| matches!(&*property.name, "RRULE" | "RDATE"));

    for occurrence in timeline.expand(from, through) {
        let override_info = selected_override(overrides, occurrence.id);
        if override_info.is_some_and(|item| item.cancelled || item.has_alarms || item.no_reminder) {
            continue;
        }
        let component = override_info.map_or(master, |item| item.component);
        let timezone = timezone_id(component).or_else(|| master_timezone.clone());
        let zone = timezone.and_then(|id| zones.iter().find(|zone| zone.id == id));
        let local_start = local_datetime(occurrence.start, zone);
        let start = if occurrence.date {
            match all_day_midnight(Date::from_civil(local_start)) {
                Ok(start) => start,
                Err(error) => {
                    result.warnings.push(format!(
                        "{}: cannot resolve all-day reminder for UID {}: {error}",
                        calendar.id, uid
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

        let event_title = override_info
            .and_then(|item| item.title.as_deref())
            .unwrap_or(title);
        result.reminders.push(Reminder {
            id: ReminderId {
                calendar_id: calendar.id.clone(),
                uid: uid.to_owned(),
                occurrence: recurring.then_some(occurrence.id),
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

fn has_alarms(component: &ical::component::IcalComponent<'_>) -> bool {
    component
        .components
        .iter()
        .any(|child| &*child.name == "VALARM")
}

fn is_cancelled(component: &ical::component::IcalComponent<'_>) -> bool {
    property_text(component, "STATUS")
        .is_some_and(|status| status.eq_ignore_ascii_case("CANCELLED"))
}
