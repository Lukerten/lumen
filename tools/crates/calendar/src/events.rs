use std::{fs, path::Path};

use ical::{
    ical::Ical, recur::IcalRecurDateTime, tree::cst::IcalCst, tz::IcalTz, value::IcalValue,
};

use crate::{
    Date, DateRange, EventOccurrence, QueryResult, format_minutes,
    series::series_in,
    source::{
        collect_direct_ics_files, local_datetime, property_text, recurrence_rule, reminder_settings,
    },
};

/// Occurrences are fetched this much wider than the requested range, so that events crossing
/// the edges are not lost to timezone offsets.
const EVENT_RANGE_PADDING: i64 = 2 * 86_400;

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
    let from = from.saturating_sub(EVENT_RANGE_PADDING);
    let until = until.saturating_add(EVENT_RANGE_PADDING);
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

    events.sort_by_key(|(start, _)| *start);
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
    for series in series_in(&calendar.components, &zones) {
        let base_title = property_text(series.master, "SUMMARY")
            .unwrap_or("(untitled event)")
            .to_owned();
        let recurrence_uses_utc = property_value(series.master, "DTSTART")
            .is_some_and(|value| value.ends_with(['Z', 'z']));

        for occurrence in series.timeline.expand(from, until) {
            let override_info = series.override_for(occurrence.id);
            if override_info.is_some_and(|item| item.cancelled) {
                continue;
            }

            let title = override_info
                .and_then(|item| item.title.clone())
                .unwrap_or_else(|| base_title.clone());
            let timezone = override_info
                .and_then(|item| item.timezone.as_deref())
                .or(series.timezone.as_deref());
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
                    uid: series.uid.to_owned(),
                    title,
                    start: format_time(occurrence.start, occurrence.date, occurrence.floating),
                    end: format_time(occurrence.end, occurrence.date, occurrence.floating),
                    all_day: occurrence.date,
                    floating: occurrence.floating,
                    timezone: timezone.map(str::to_owned),
                    recurring: series.recurring,
                    recurrence_id: series.recurring.then(|| {
                        format_recurrence_id(occurrence.id, occurrence.date, recurrence_uses_utc)
                    }),
                    recurrence_rule: recurrence_rule(series.master),
                    reminders: override_info.map_or_else(
                        || reminder_settings(series.master),
                        |item| item.reminders.clone(),
                    ),
                    local_start: format_local_datetime(occurrence.start, occurrence.date, zone),
                    local_end: format_local_datetime(occurrence.end, occurrence.date, zone),
                    duration_label: duration_label(
                        occurrence.start,
                        occurrence.end,
                        occurrence.date,
                    ),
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

fn duration_label(start: i64, end: i64, all_day: bool) -> String {
    if all_day {
        "All day".into()
    } else {
        format_minutes((end - start) / 60)
    }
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
