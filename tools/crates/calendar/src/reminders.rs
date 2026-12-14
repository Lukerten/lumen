use std::{collections::BTreeSet, fs, path::Path};

use ical::{
    alarm::IcalAlarms,
    param::IcalParam,
    recur::{IcalRecurDateTime, instant::IcalRecurTimeline, set::IcalRecurOverride},
    tree::cst::IcalCst,
    tz::IcalTz,
    value::IcalValue,
};
use jiff::tz::TimeZone;

use crate::{
    Calendar, Date, apply_preferences, discover_calendars,
    source::{collect_ics_files, property_text},
};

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
    let mut files = Vec::new();
    collect_ics_files(calendar.path(), &mut files, &mut result.warnings)?;
    files.sort();

    for path in files {
        let contents = match fs::read(&path) {
            Ok(contents) => contents,
            Err(error) => {
                result.warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        for parsed in IcalCst::parse_many(&contents) {
            match parsed {
                Ok(parsed) => {
                    let decoded = parsed.decode();
                    collect_component_reminders(
                        &decoded.components,
                        &path,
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
    Ok(())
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
                selected_override(&overrides, id).is_some_and(|item| item.cancelled)
            }) {
                continue;
            }
            if firing.over.is_some_and(|id| {
                overrides
                    .iter()
                    .any(|item| item.recurrence.id == id && item.cancelled)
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
        if override_info.is_some_and(|item| item.cancelled || item.has_alarms) {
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

fn timezone_id(component: &ical::component::IcalComponent<'_>) -> Option<String> {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")?
        .params
        .iter()
        .find_map(|parameter| match parameter {
            IcalParam::TzId(timezone) => Some(timezone.to_string()),
            _ => None,
        })
}

fn local_datetime(seconds: i64, zone: Option<&IcalTz>) -> IcalRecurDateTime {
    zone.map_or_else(
        || IcalRecurDateTime::from_seconds(seconds),
        |zone| zone.local(seconds),
    )
}

fn all_day_midnight(date: Date) -> Result<i64, std::io::Error> {
    let zone = TimeZone::try_system().map_err(std::io::Error::other)?;
    let timezone_id = zone
        .iana_name()
        .ok_or_else(|| std::io::Error::other("system timezone has no IANA identifier"))?;
    let local_date = format!("{date}")
        .parse::<jiff::civil::Date>()
        .map_err(std::io::Error::other)?;
    let midnight = local_date
        .at(0, 0, 0, 0)
        .in_tz(timezone_id)
        .map_err(std::io::Error::other)?;
    Ok(midnight.timestamp().as_second())
}

fn context_for(
    component: &ical::component::IcalComponent<'_>,
    occurrence: Option<IcalRecurDateTime>,
) -> String {
    let date_only = is_all_day(component);
    let datetime = occurrence.or_else(|| start_datetime(component));
    datetime.map_or_else(
        || "event time unavailable".into(),
        |datetime| local_context(datetime, date_only),
    )
}

fn start_datetime(component: &ical::component::IcalComponent<'_>) -> Option<IcalRecurDateTime> {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")
        .and_then(|property| match &property.value {
            IcalValue::Date(value) => IcalRecurDateTime::parse(&value.0).ok(),
            IcalValue::DateTime(value) => IcalRecurDateTime::parse(&value.0).ok(),
            _ => None,
        })
}

fn is_all_day(component: &ical::component::IcalComponent<'_>) -> bool {
    component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")
        .is_some_and(|property| matches!(property.value, IcalValue::Date(_)))
}

fn local_context(datetime: IcalRecurDateTime, date_only: bool) -> String {
    if date_only {
        format!(
            "{:04}-{:02}-{:02}",
            datetime.year, datetime.month, datetime.day
        )
    } else {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            datetime.year, datetime.month, datetime.day, datetime.hour, datetime.minute
        )
    }
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{all_day_midnight, reminders_until};

    #[test]
    fn reminder_query_uses_fallback_alarm_and_calendar_visibility() {
        let root = temp_directory();
        let calendar = root.join("work");
        fs::create_dir_all(&calendar).unwrap();
        let start = ical::recur::IcalRecurDateTime::parse("20261215T120000Z")
            .unwrap()
            .seconds();
        fs::write(
            calendar.join("events.ics"),
            concat!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n",
                "UID:reminder-test\r\nDTSTART:20261215T120000Z\r\nDTEND:20261215T130000Z\r\n",
                "SUMMARY:Future event\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            ),
        )
        .unwrap();
        let due = reminders_until(
            &root,
            &root.join("missing-config.yaml"),
            start - 7200,
            start,
        )
        .unwrap();
        assert_eq!(due.reminders.len(), 1);
        assert_eq!(due.reminders[0].scheduled_at, start - 3600);
        assert!(
            reminders_until(
                &root,
                &root.join("missing-config.yaml"),
                start - 3500,
                start,
            )
            .unwrap()
            .reminders
            .is_empty()
        );

        fs::create_dir_all(root.join("settings")).unwrap();
        fs::write(
            root.join("settings/calendars.yaml"),
            "version: 1\ncalendars:\n  work:\n    visible: false\n",
        )
        .unwrap();
        assert!(
            reminders_until(
                &root,
                &root.join("settings/calendars.yaml"),
                start - 7200,
                start,
            )
            .unwrap()
            .reminders
            .is_empty()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn native_valarm_rules_resolve_day_durations_across_dst() {
        let root = temp_directory();
        let calendar = root.join("work");
        fs::create_dir_all(&calendar).unwrap();
        fs::write(
            calendar.join("events.ics"),
            concat!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n",
                "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n",
                "BEGIN:STANDARD\r\nDTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\n",
                "TZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\nEND:STANDARD\r\n",
                "BEGIN:DAYLIGHT\r\nDTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\n",
                "TZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\n",
                "BEGIN:VEVENT\r\nUID:dst-event\r\nDTSTART;TZID=America/New_York:20240311T090000\r\n",
                "DTEND;TZID=America/New_York:20240311T100000\r\nSUMMARY:DST event\r\n",
                "BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-P1D\r\nEND:VALARM\r\n",
                "END:VEVENT\r\nEND:VCALENDAR\r\n"
            ),
        )
        .unwrap();
        let at_nine_local = ical::recur::IcalRecurDateTime::parse("20240310T130000Z")
            .unwrap()
            .seconds();
        let result = reminders_until(
            &root,
            &root.join("config.yaml"),
            at_nine_local - 60,
            at_nine_local + 60,
        )
        .unwrap();
        assert_eq!(result.reminders.len(), 1);
        assert_eq!(result.reminders[0].scheduled_at, at_nine_local);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn all_day_fallback_uses_local_midnight() {
        let root = temp_directory();
        let calendar = root.join("work");
        fs::create_dir_all(&calendar).unwrap();
        let midnight = all_day_midnight("2026-12-15".parse().unwrap()).unwrap();
        fs::write(
            calendar.join("events.ics"),
            concat!(
                "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n",
                "UID:all-day\r\nDTSTART;VALUE=DATE:20261215\r\nDTEND;VALUE=DATE:20261216\r\n",
                "SUMMARY:All day\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
            ),
        )
        .unwrap();
        let result =
            reminders_until(&root, &root.join("config.yaml"), midnight - 7200, midnight).unwrap();
        assert_eq!(result.reminders.len(), 1);
        assert_eq!(result.reminders[0].scheduled_at, midnight - 3600);
        fs::remove_dir_all(root).unwrap();
    }

    fn temp_directory() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("lumen-reminders-{}-{nonce}", std::process::id()))
    }
}
