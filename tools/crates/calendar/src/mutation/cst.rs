use std::borrow::Cow;

use ical::tree::cst::{IcalCst, IcalItem};

use super::{
    EventPatch, MutatedEvent, ReminderPatch, format::alarm_lines, parse_document,
    time::move_component,
};
use crate::{CalendarError, ical_time::IcalTime, ical_time::from_property};

pub(super) fn apply_patch(
    event: &mut IcalCst<'_>,
    patch: &EventPatch,
) -> Result<Option<(String, i64)>, CalendarError> {
    let required_timezone = match &patch.start {
        Some(start) => move_component(event, start, patch.end.as_deref())?,
        None if patch.end.is_some() => {
            return Err(CalendarError::EndWithoutStart);
        }
        None => None,
    };
    if let Some(summary) = &patch.summary {
        set_or_insert_property(event, "SUMMARY", summary)?;
    }
    for (name, value) in [
        ("DESCRIPTION", &patch.description),
        ("LOCATION", &patch.location),
    ] {
        if let Some(value) = value {
            match value {
                Some(value) => set_or_insert_property(event, name, value)?,
                None => remove_properties(event, &[name]),
            }
        }
    }
    if let Some(reminders) = &patch.reminders {
        event.items.retain(|item| match item {
            IcalItem::Component(component) => !component
                .begin
                .as_ref()
                .is_some_and(|begin| begin.raw_value_str().eq_ignore_ascii_case("VALARM")),
            _ => true,
        });
        remove_properties(event, &["X-LUMEN-NO-REMINDER"]);
        match reminders {
            ReminderPatch::Set(offsets) => {
                for offset in offsets {
                    let alarm_text = format!("{}\r\n", alarm_lines(*offset)?.join("\r\n"));
                    let alarm = parse_document(alarm_text.as_bytes(), "VALARM")?;
                    event.push_component(alarm.into_static());
                }
            }
            ReminderPatch::None => set_or_insert_property(event, "X-LUMEN-NO-REMINDER", "TRUE")?,
        }
    }
    Ok(required_timezone)
}

pub(super) fn set_property_value(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), CalendarError> {
    let line = property_line_mut(event, name).ok_or_else(|| {
        CalendarError::Invalid(format!("event is missing required {name} property"))
    })?;
    line.value.set(&[value]);
    Ok(())
}

pub(super) fn set_or_insert_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), CalendarError> {
    if property_line(event, name).is_some() {
        set_property_value(event, name, value)
    } else {
        let mut line = ical::tree::line::IcalLine::text(name.to_owned(), "");
        line.value.set(&[value]);
        event.push_line(line);
        Ok(())
    }
}

pub(super) fn set_timed_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
    timezone_id: &str,
) -> Result<(), CalendarError> {
    set_or_insert_property(event, name, value)?;
    let line = property_line_mut(event, name)
        .ok_or_else(|| CalendarError::Invalid(format!("could not set {name}")))?;
    line.params.retain(|parameter| {
        !parameter.name.get().eq_ignore_ascii_case("VALUE")
            && !parameter.name.get().eq_ignore_ascii_case("TZID")
    });
    line.params.push(ical::tree::param::node::IcalParamNode {
        name: ical::tree::leaf::IcalLeaf(Cow::Borrowed("TZID")),
        values: vec![ical::tree::leaf::IcalLeaf(Cow::Owned(
            timezone_id.to_owned(),
        ))],
        escaper: ical::tree::codec::mode::Escaper::Modern,
    });
    Ok(())
}

pub(super) fn set_date_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), CalendarError> {
    set_or_insert_property(event, name, value)?;
    let line = property_line_mut(event, name)
        .ok_or_else(|| CalendarError::Invalid(format!("could not set {name}")))?;
    line.params.retain(|parameter| {
        !parameter.name.get().eq_ignore_ascii_case("VALUE")
            && !parameter.name.get().eq_ignore_ascii_case("TZID")
    });
    line.params
        .push(ical::tree::param::node::IcalParamNode::parse("VALUE=DATE"));
    Ok(())
}

pub(super) fn property_line<'a, 'b>(
    event: &'a IcalCst<'b>,
    name: &str,
) -> Option<&'a ical::tree::line::IcalLine<'b>> {
    event.items.iter().find_map(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case(name) => Some(line),
        _ => None,
    })
}

pub(super) fn property_line_mut<'a, 'b>(
    event: &'a mut IcalCst<'b>,
    name: &str,
) -> Option<&'a mut ical::tree::line::IcalLine<'b>> {
    event.items.iter_mut().find_map(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case(name) => Some(line),
        _ => None,
    })
}

pub(super) fn property_value(event: &IcalCst<'_>, name: &str) -> Option<String> {
    event.items.iter().find_map(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case(name) => {
            Some(line.value.decode().into_owned())
        }
        _ => None,
    })
}

pub(super) fn has_property(event: &IcalCst<'_>, name: &str) -> bool {
    event.items.iter().any(
        |item| matches!(item, IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case(name)),
    )
}

pub(super) fn is_recurring_master(event: &IcalCst<'_>) -> bool {
    has_property(event, "RRULE") || has_property(event, "RDATE") || has_property(event, "EXDATE")
}

pub(super) fn remove_properties(event: &mut IcalCst<'_>, names: &[&str]) {
    event.items.retain(|item| match item {
        IcalItem::Prop(line) => !names
            .iter()
            .any(|name| line.name.get().eq_ignore_ascii_case(name)),
        _ => true,
    });
}

pub(super) fn event_uid(event: &IcalCst<'_>) -> Option<String> {
    property_value(event, "UID")
}

/// Reads a DATE, DATE-TIME or zoned DATE-TIME property. Missing properties give `None`.
pub(super) fn time_property(
    event: &IcalCst<'_>,
    name: &str,
) -> Result<Option<IcalTime>, CalendarError> {
    let Some(line) = property_line(event, name) else {
        return Ok(None);
    };
    let value = line.value.decode();
    let tzid = tzid_param(line);
    from_property(&value, tzid.as_deref()).map(Some)
}

/// Writes a time property with the parameters its shape needs.
pub(super) fn set_time_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &IcalTime,
) -> Result<(), CalendarError> {
    let text = value.to_value();
    match value {
        IcalTime::Date(_) => set_date_property(event, name, &text),
        IcalTime::Zoned(_, zone) => set_timed_property(event, name, &text, zone),
        IcalTime::Floating(_) | IcalTime::Utc(_) => set_or_insert_property(event, name, &text),
    }
}

fn tzid_param(line: &ical::tree::line::IcalLine<'_>) -> Option<String> {
    line.params.iter().find_map(|parameter| {
        if parameter.name.get().eq_ignore_ascii_case("TZID") {
            parameter
                .values
                .first()
                .map(|value| value.get().trim_matches('"').to_owned())
        } else {
            None
        }
    })
}

pub(super) fn mutation_event(event: &IcalCst<'_>) -> MutatedEvent {
    let start = property_value(event, "DTSTART");
    let start_time = time_property(event, "DTSTART").ok().flatten();
    let (all_day, floating, timezone) = match &start_time {
        Some(IcalTime::Date(_)) => (true, false, None),
        Some(IcalTime::Floating(_)) => (false, true, None),
        Some(IcalTime::Utc(_)) => (false, false, None),
        Some(IcalTime::Zoned(_, zone)) => (false, false, Some(zone.clone())),
        None => (false, false, None),
    };
    let decoded = event.decode();
    let component = decoded.components.first();
    MutatedEvent {
        uid: event_uid(event).unwrap_or_default(),
        summary: property_value(event, "SUMMARY"),
        description: property_value(event, "DESCRIPTION"),
        location: property_value(event, "LOCATION"),
        start: start.clone(),
        end: property_value(event, "DTEND"),
        recurrence_id: property_value(event, "RECURRENCE-ID"),
        all_day,
        floating,
        timezone,
        recurrence_rule: component.and_then(crate::source::recurrence_rule),
        reminders: component.map(crate::source::reminder_settings).unwrap_or(
            crate::ReminderSettings {
                mode: crate::model::ReminderMode::Fallback,
                offsets_seconds: Vec::new(),
            },
        ),
    }
}

pub(super) fn is_event(component: &IcalCst<'_>) -> bool {
    component
        .begin
        .as_ref()
        .is_some_and(|line| line.raw_value_str().eq_ignore_ascii_case("VEVENT"))
}

pub(super) fn component_at<'a, 'b>(
    calendar: &'a IcalCst<'b>,
    index: usize,
) -> Result<&'a IcalCst<'b>, CalendarError> {
    match calendar.items.get(index) {
        Some(IcalItem::Component(component)) => Ok(component),
        _ => Err(CalendarError::Invalid(
            "selected event component is missing".into(),
        )),
    }
}

pub(super) fn component_at_mut<'a, 'b>(
    calendar: &'a mut IcalCst<'b>,
    index: usize,
) -> Result<&'a mut IcalCst<'b>, CalendarError> {
    match calendar.items.get_mut(index) {
        Some(IcalItem::Component(component)) => Ok(component),
        _ => Err(CalendarError::Invalid(
            "selected event component is missing".into(),
        )),
    }
}
