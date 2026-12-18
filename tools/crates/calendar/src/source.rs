use std::{
    fs,
    path::{Path, PathBuf},
};

use ical::{
    component::IcalComponent, param::IcalParam, recur::IcalRecurDateTime, tz::IcalTz,
    value::IcalValue,
};

use crate::model::ReminderMode;

pub fn collect_direct_ics_files(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ics"))
        {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

pub(crate) fn property_text<'a>(component: &'a IcalComponent<'_>, name: &str) -> Option<&'a str> {
    component
        .props
        .iter()
        .find(|property| &*property.name == name)
        .and_then(|property| match &property.value {
            IcalValue::Text(text) => Some(text.0.as_ref()),
            _ => None,
        })
}

/// The TZID parameter of DTSTART, if the event is written in a named zone.
pub(crate) fn timezone_id(component: &IcalComponent<'_>) -> Option<String> {
    let start = component
        .props
        .iter()
        .find(|property| &*property.name == "DTSTART")?;
    start.params.iter().find_map(|parameter| match parameter {
        IcalParam::TzId(timezone) => Some(timezone.to_string()),
        _ => None,
    })
}

/// The wall-clock time of an instant in `zone`, or in UTC when there is no zone.
pub(crate) fn local_datetime(seconds: i64, zone: Option<&IcalTz>) -> IcalRecurDateTime {
    zone.map_or_else(
        || IcalRecurDateTime::from_seconds(seconds),
        |zone| zone.local(seconds),
    )
}

pub(crate) fn is_cancelled(component: &IcalComponent<'_>) -> bool {
    property_text(component, "STATUS")
        .is_some_and(|status| status.eq_ignore_ascii_case("CANCELLED"))
}

pub(crate) fn reminder_settings(component: &IcalComponent<'_>) -> crate::ReminderSettings {
    let alarms = component
        .components
        .iter()
        .filter(|alarm| &*alarm.name == "VALARM")
        .collect::<Vec<_>>();
    if alarms.is_empty() {
        return crate::ReminderSettings {
            mode: if property_true(component, "X-LUMEN-NO-REMINDER") {
                ReminderMode::Disabled
            } else {
                ReminderMode::Fallback
            },
            offsets_seconds: Vec::new(),
        };
    }
    let mut offsets = Vec::new();
    let mut supported = true;
    for alarm in alarms {
        if !property_text(alarm, "ACTION")
            .is_some_and(|action| action.eq_ignore_ascii_case("DISPLAY"))
        {
            supported = false;
        }
        let trigger = alarm
            .props
            .iter()
            .find(|property| &*property.name == "TRIGGER");
        match trigger.map(|property| &property.value) {
            Some(IcalValue::Duration(duration)) if duration.0.starts_with('-') => {
                match duration
                    .seconds()
                    .and_then(|seconds| seconds.checked_abs())
                    .and_then(|seconds| u32::try_from(seconds).ok())
                {
                    Some(seconds) if seconds > 0 => offsets.push(seconds),
                    _ => supported = false,
                }
            }
            _ => supported = false,
        }
    }
    offsets.sort_unstable();
    crate::ReminderSettings {
        mode: if supported {
            ReminderMode::Configured
        } else {
            ReminderMode::Unsupported
        },
        offsets_seconds: offsets,
    }
}

pub(crate) fn property_true(component: &IcalComponent<'_>, name: &str) -> bool {
    component
        .props
        .iter()
        .find(|property| &*property.name == name)
        .is_some_and(|property| match &property.value {
            IcalValue::Boolean(value) => value.0.eq_ignore_ascii_case("TRUE"),
            IcalValue::Text(value) => value.0.eq_ignore_ascii_case("TRUE"),
            IcalValue::Unknown(value) => value
                .components
                .first()
                .and_then(|parts| parts.first())
                .is_some_and(|value| value.eq_ignore_ascii_case("TRUE")),
            _ => false,
        })
}

pub(crate) fn recurrence_rule(component: &IcalComponent<'_>) -> Option<String> {
    component
        .props
        .iter()
        .find_map(|property| {
            (&*property.name == "RRULE").then(|| match &property.value {
                IcalValue::Recur(rule) => rule.0.to_string(),
                _ => String::new(),
            })
        })
        .filter(|rule| !rule.is_empty())
}
