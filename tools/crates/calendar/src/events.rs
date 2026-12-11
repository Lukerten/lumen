use std::{collections::BTreeSet, fs, path::Path};

use ical::{
    ical::Ical,
    param::IcalParam,
    recur::{IcalRecurDateTime, instant::IcalRecurTimeline, set::IcalRecurOverride},
    tree::cst::IcalCst,
    tz::IcalTz,
};

use crate::{
    Date, DateRange, EventOccurrence, QueryResult,
    source::{collect_ics_files, property_text},
};

/// Reads `.ics` files recursively and returns occurrences overlapping `range`.
/// A bad file is reported as a warning while other files continue to be read.
pub fn events_in_range(directory: &Path, range: DateRange) -> Result<QueryResult, std::io::Error> {
    let mut files = Vec::new();
    let mut result = QueryResult::default();
    collect_ics_files(directory, &mut files, &mut result.warnings)?;
    files.sort();

    let (from, until) = range.seconds();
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
                    collect_calendar_events(&decoded, from, until, &mut events);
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
                ))
            })
            .collect::<Vec<_>>();
        let base_title = property_text(master, "SUMMARY")
            .unwrap_or("(untitled event)")
            .to_owned();
        let timezone = timezone_id(master);

        for occurrence in timeline.expand(from, until) {
            let override_info = overrides
                .iter()
                .find(|(recurrence, _, _)| recurrence.id == occurrence.id);
            if override_info.is_some_and(|(_, _, cancelled)| *cancelled) {
                continue;
            }

            let title = override_info
                .and_then(|(_, title, _)| title.clone())
                .unwrap_or_else(|| base_title.clone());
            let local_date = Date::from_civil(occurrence.id);
            let local_last_date = last_local_date(occurrence, local_date);
            events.push((
                occurrence.start,
                EventOccurrence {
                    uid: uid.clone(),
                    title,
                    start: format_time(occurrence.start, occurrence.date, occurrence.floating),
                    end: format_time(occurrence.end, occurrence.date, occurrence.floating),
                    all_day: occurrence.date,
                    floating: occurrence.floating,
                    timezone: timezone.clone(),
                    local_date,
                    local_time: (!occurrence.date)
                        .then(|| format!("{:02}:{:02}", occurrence.id.hour, occurrence.id.minute)),
                    local_last_date,
                },
            ));
        }
    }
}

fn last_local_date(occurrence: ical::recur::instant::IcalRecurInstant, start: Date) -> Date {
    let duration = occurrence.end.saturating_sub(occurrence.start).max(0);
    let local_seconds = i64::from(occurrence.id.hour) * 3600
        + i64::from(occurrence.id.minute) * 60
        + i64::from(occurrence.id.second);
    let day_offset = if occurrence.date {
        duration
            .saturating_add(86_399)
            .div_euclid(86_400)
            .saturating_sub(1)
    } else if duration == 0 {
        0
    } else {
        (local_seconds + duration - 1).div_euclid(86_400)
    } as usize;
    start.add_days(day_offset).unwrap_or(start)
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
