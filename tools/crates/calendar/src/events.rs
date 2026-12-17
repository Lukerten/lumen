use std::{collections::BTreeSet, fs, path::Path};

use ical::{
    ical::Ical,
    param::IcalParam,
    recur::{IcalRecurDateTime, instant::IcalRecurTimeline, set::IcalRecurOverride},
    tree::cst::IcalCst,
    tz::IcalTz,
    value::IcalValue,
};

use crate::{
    Date, DateRange, EventOccurrence, QueryResult,
    source::{
        collect_direct_ics_files, collect_ics_files, property_text, recurrence_rule,
        reminder_settings,
    },
};

pub fn events_in_range(directory: &Path, range: DateRange) -> Result<QueryResult, std::io::Error> {
    let mut files = Vec::new();
    let mut result = QueryResult::default();
    collect_ics_files(directory, &mut files, &mut result.warnings)?;
    files.sort();

    collect_events(files, range, result)
}

pub(crate) fn events_in_calendar(
    directory: &Path,
    range: DateRange,
) -> Result<QueryResult, std::io::Error> {
    let files = collect_direct_ics_files(directory)?;
    collect_events(files, range, QueryResult::default())
}

fn collect_events(
    files: Vec<std::path::PathBuf>,
    range: DateRange,
    mut result: QueryResult,
) -> Result<QueryResult, std::io::Error> {
    let (from, until) = range.seconds();
    let from = from.saturating_sub(2 * 86_400);
    let until = until.saturating_add(2 * 86_400);
    let mut events = Vec::new();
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
                Ok(calendar) => {
                    let decoded = calendar.decode();
                    collect_calendar_events(&decoded, range, from, until, &mut events);
                }
                Err(error) => result.warnings.push(format!("{}: {error}", path.display())),
            }
        }
    }

    events.sort_by(|left, right| left.0.cmp(&right.0));
    result.events = events.into_iter().map(|(_, event)| event).collect();
    Ok(result)
}

fn collect_calendar_events(
    calendar: &Ical<'_>,
    range: DateRange,
    from: i64,
    until: i64,
    events: &mut Vec<(i64, EventOccurrence)>,
) {
    let zones = IcalTz::of_components(&calendar.components);
    let series = calendar
        .components
        .iter()
        .filter(|component| &*component.name == "VEVENT")
        .filter_map(|component| property_text(component, "UID").map(|uid| (uid, component)))
        .filter(|(_, component)| property_text(component, "RECURRENCE-ID").is_none())
        .collect::<Vec<_>>();
    let uids: BTreeSet<String> = series.iter().map(|(uid, _)| (*uid).to_owned()).collect();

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

        let timeline = IcalRecurTimeline::of_uid(&calendar.components, &uid, &zones);
        let overrides = calendar
            .components
            .iter()
            .filter(|component| {
                &*component.name == "VEVENT"
                    && property_text(component, "UID") == Some(uid.as_str())
            })
            .filter_map(|component| {
                let recurrence =
                    IcalRecurOverride::of_component(component, &timeline.set().zone, &zones)?;
                Some((
                    recurrence,
                    property_text(component, "SUMMARY").map(str::to_owned),
                    is_cancelled(component),
                    timezone_id(component),
                    reminder_settings(component),
                ))
            })
            .collect::<Vec<_>>();
        let base_title = property_text(master, "SUMMARY")
            .unwrap_or("(untitled event)")
            .to_owned();
        let master_timezone = timezone_id(master);
        let recurring = master
            .props
            .iter()
            .any(|property| matches!(&*property.name, "RRULE" | "RDATE"));
        let recurrence_uses_utc =
            property_value(master, "DTSTART").is_some_and(|value| value.ends_with(['Z', 'z']));

        for occurrence in timeline.expand(from, until) {
            let override_info = overrides
                .iter()
                .find(|(recurrence, _, _, _, _)| recurrence.id == occurrence.id);
            let reminder_override = override_info.or_else(|| {
                overrides
                    .iter()
                    .filter(|(recurrence, _, _, _, _)| {
                        recurrence.this_and_future && recurrence.id < occurrence.id
                    })
                    .max_by_key(|(recurrence, _, _, _, _)| recurrence.id)
            });
            if override_info.is_some_and(|(_, _, cancelled, _, _)| *cancelled) {
                continue;
            }

            let title = override_info
                .and_then(|(_, title, _, _, _)| title.clone())
                .unwrap_or_else(|| base_title.clone());
            let timezone = override_info
                .and_then(|(_, _, _, timezone, _)| timezone.as_deref())
                .or(master_timezone.as_deref());
            let zone = timezone.and_then(|id| zones.iter().find(|zone| zone.id == id));
            let local_start = local_datetime(occurrence.start, zone);
            let local_date = Date::from_civil(local_start);
            let last_instant = if occurrence.end > occurrence.start {
                occurrence.end - 1
            } else {
                occurrence.start
            };
            let local_last_date = Date::from_civil(local_datetime(last_instant, zone));
            if !range.overlaps_local_dates(local_date, local_last_date) {
                continue;
            }

            events.push((
                occurrence.start,
                EventOccurrence {
                    uid: uid.clone(),
                    title,
                    start: format_time(occurrence.start, occurrence.date, occurrence.floating),
                    end: format_time(occurrence.end, occurrence.date, occurrence.floating),
                    all_day: occurrence.date,
                    floating: occurrence.floating,
                    timezone: timezone.map(str::to_owned),
                    recurring,
                    recurrence_id: recurring.then(|| {
                        format_recurrence_id(occurrence.id, occurrence.date, recurrence_uses_utc)
                    }),
                    recurrence_rule: recurrence_rule(master),
                    reminders: reminder_override
                        .map(|(_, _, _, _, reminders)| reminders.clone())
                        .unwrap_or_else(|| reminder_settings(master)),
                    local_start: format_local_datetime(occurrence.start, occurrence.date, zone),
                    local_end: format_local_datetime(occurrence.end, occurrence.date, zone),
                    local_date,
                    sort_start: occurrence.start,
                    local_time: (!occurrence.date)
                        .then(|| format!("{:02}:{:02}", local_start.hour, local_start.minute)),
                    local_last_date,
                },
            ));
        }
    }
}

fn property_value<'a>(
    component: &'a ical::component::IcalComponent<'_>,
    name: &str,
) -> Option<&'a str> {
    component
        .props
        .iter()
        .find(|property| &*property.name == name)
        .and_then(|property| match &property.value {
            IcalValue::DateTime(value) => Some(value.0.as_ref()),
            IcalValue::Date(value) => Some(value.0.as_ref()),
            _ => None,
        })
}

fn format_recurrence_id(value: IcalRecurDateTime, all_day: bool, utc: bool) -> String {
    if all_day {
        return format!("{:04}{:02}{:02}", value.year, value.month, value.day);
    }
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}{}",
        value.year,
        value.month,
        value.day,
        value.hour,
        value.minute,
        value.second,
        if utc { "Z" } else { "" }
    )
}

fn local_datetime(seconds: i64, zone: Option<&IcalTz>) -> IcalRecurDateTime {
    zone.map_or_else(
        || IcalRecurDateTime::from_seconds(seconds),
        |zone| zone.local(seconds),
    )
}

fn timezone_id(component: &ical::component::IcalComponent<'_>) -> Option<String> {
    let start = component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")?;
    start.params.iter().find_map(|parameter| match parameter {
        IcalParam::TzId(timezone) => Some(timezone.to_string()),
        _ => None,
    })
}

fn is_cancelled(component: &ical::component::IcalComponent<'_>) -> bool {
    property_text(component, "STATUS")
        .is_some_and(|status| status.eq_ignore_ascii_case("CANCELLED"))
}

fn format_time(seconds: i64, all_day: bool, floating: bool) -> String {
    let time = IcalRecurDateTime::from_seconds(seconds);
    if all_day {
        format!("{:04}-{:02}-{:02}", time.year, time.month, time.day)
    } else if floating {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            time.year, time.month, time.day, time.hour, time.minute, time.second
        )
    } else {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
            time.year, time.month, time.day, time.hour, time.minute, time.second
        )
    }
}

fn format_local_datetime(seconds: i64, all_day: bool, zone: Option<&IcalTz>) -> String {
    let time = local_datetime(seconds, zone);
    if all_day {
        format!("{:04}-{:02}-{:02}", time.year, time.month, time.day)
    } else {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            time.year, time.month, time.day, time.hour, time.minute, time.second
        )
    }
}
