use std::borrow::Cow;

use super::*;

pub(super) fn apply_patch(
    event: &mut IcalCst<'_>,
    patch: &EventPatch,
) -> Result<(), MutationError> {
    if let Some(start) = &patch.start {
        move_component(event, start, patch.end.as_deref())?;
    } else if patch.end.is_some() {
        return Err(MutationError::Invalid(
            "an end date/time requires a start date/time".into(),
        ));
    }
    if let Some(summary) = &patch.summary {
        set_text_property(event, "SUMMARY", summary)?;
    }
    for (name, value) in [
        ("DESCRIPTION", &patch.description),
        ("LOCATION", &patch.location),
    ] {
        if let Some(value) = value {
            match value {
                Some(value) => set_text_property(event, name, value)?,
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
            ReminderPatch::None => set_text_property(event, "X-LUMEN-NO-REMINDER", "TRUE")?,
        }
    }
    Ok(())
}

pub(super) fn set_text_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), MutationError> {
    if let Some(line) = property_line_mut(event, name) {
        line.value.set(&[value]);
    } else {
        let mut line = ical::tree::line::IcalLine::text(name.to_owned(), "");
        line.value.set(&[value]);
        event.push_line(line);
    }
    Ok(())
}

pub(super) fn set_property_value(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), MutationError> {
    let line = property_line_mut(event, name).ok_or_else(|| {
        MutationError::Invalid(format!("event is missing required {name} property"))
    })?;
    line.value.set(&[value]);
    Ok(())
}

pub(super) fn set_or_insert_property(
    event: &mut IcalCst<'_>,
    name: &str,
    value: &str,
) -> Result<(), MutationError> {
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
) -> Result<(), MutationError> {
    set_or_insert_property(event, name, value)?;
    let line = property_line_mut(event, name)
        .ok_or_else(|| MutationError::Invalid(format!("could not set {name}")))?;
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
) -> Result<(), MutationError> {
    set_or_insert_property(event, name, value)?;
    let line = property_line_mut(event, name)
        .ok_or_else(|| MutationError::Invalid(format!("could not set {name}")))?;
    line.params.retain(|parameter| {
        !parameter.name.get().eq_ignore_ascii_case("VALUE")
            && !parameter.name.get().eq_ignore_ascii_case("TZID")
    });
    line.params
        .push(ical::tree::param::node::IcalParamNode::parse("VALUE=DATE"));
    Ok(())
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

pub(super) fn mutation_event(event: &IcalCst<'_>) -> MutatedEvent {
    let start = property_value(event, "DTSTART");
    let start_line = property_line(event, "DTSTART");
    let timezone = start_line.and_then(|line| {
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
    });
    let all_day = start.as_deref().is_some_and(|value| value.len() == 8);
    let floating = !all_day
        && timezone.is_none()
        && !start.as_deref().is_some_and(|value| value.ends_with('Z'));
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
                mode: "fallback",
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
) -> Result<&'a IcalCst<'b>, MutationError> {
    match calendar.items.get(index) {
        Some(IcalItem::Component(component)) => Ok(component),
        _ => Err(MutationError::Invalid(
            "selected event component is missing".into(),
        )),
    }
}

pub(super) fn component_at_mut<'a, 'b>(
    calendar: &'a mut IcalCst<'b>,
    index: usize,
) -> Result<&'a mut IcalCst<'b>, MutationError> {
    match calendar.items.get_mut(index) {
        Some(IcalItem::Component(component)) => Ok(component),
        _ => Err(MutationError::Invalid(
            "selected event component is missing".into(),
        )),
    }
}
