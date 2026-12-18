use ical::tree::cst::{IcalCst, IcalItem};
use jiff::Timestamp;

use super::{
    RecurrenceScope, SelectedScope,
    cst::{
        event_uid, has_property, is_event, property_value, remove_properties, set_property_value,
        set_time_property, time_property,
    },
};
use crate::{
    CalendarError,
    ical_time::{IcalTime, date_prefix, days_between},
};

pub(super) fn locate_master(calendar: &IcalCst<'_>, uid: &str) -> Result<usize, CalendarError> {
    let matches = calendar
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| match item {
            IcalItem::Component(component)
                if is_event(component)
                    && event_uid(component).as_deref() == Some(uid)
                    && !has_property(component, "RECURRENCE-ID") =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(CalendarError::EventNotFound(uid.to_owned())),
        _ => Err(CalendarError::DuplicateUid(uid.to_owned())),
    }
}

pub(super) fn find_exception(
    calendar: &IcalCst<'_>,
    uid: &str,
    recurrence_id: &str,
) -> Option<usize> {
    calendar.items.iter().enumerate().find_map(|(index, item)| {
        let IcalItem::Component(component) = item else {
            return None;
        };
        (is_event(component)
            && event_uid(component).as_deref() == Some(uid)
            && property_value(component, "RECURRENCE-ID").as_deref() == Some(recurrence_id))
        .then_some(index)
    })
}

pub(super) fn has_range(event: &IcalCst<'_>) -> bool {
    event.items.iter().any(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("RECURRENCE-ID") => line
            .params
            .iter()
            .any(|param| param.name.get().eq_ignore_ascii_case("RANGE")),
        _ => false,
    })
}

pub(super) fn select_scope(
    recurring: bool,
    recurrence_id: Option<&str>,
    scope: Option<RecurrenceScope>,
) -> Result<SelectedScope<'_>, CalendarError> {
    if !recurring {
        if recurrence_id.is_some() || scope.is_some() {
            return Err(CalendarError::UnexpectedRecurrenceOptions);
        }
        return Ok(SelectedScope::All);
    }
    let scope = scope.ok_or(CalendarError::ScopeRequired)?;
    match (scope, recurrence_id) {
        (RecurrenceScope::All, None) => Ok(SelectedScope::All),
        (RecurrenceScope::All, Some(_)) => Err(CalendarError::UnexpectedRecurrenceId),
        (RecurrenceScope::Upcoming, Some(id)) if !id.trim().is_empty() => {
            Ok(SelectedScope::Upcoming(id))
        }
        (RecurrenceScope::Instance, Some(id)) if !id.trim().is_empty() => {
            Ok(SelectedScope::Instance(id))
        }
        (RecurrenceScope::Upcoming | RecurrenceScope::Instance, _) => {
            Err(CalendarError::MissingRecurrenceId)
        }
    }
}

pub(super) fn clone_exception(
    master: &IcalCst<'_>,
    recurrence_id: &str,
    upcoming: bool,
) -> Result<IcalCst<'static>, CalendarError> {
    let mut event = master.clone().into_static();
    let start_line = event
        .items
        .iter()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("DTSTART") => {
                Some(line.clone())
            }
            _ => None,
        })
        .ok_or_else(|| CalendarError::Invalid("recurring event has no DTSTART".into()))?;
    let start = time_property(master, "DTSTART")?
        .ok_or_else(|| CalendarError::Invalid("recurring event has no DTSTART".into()))?;
    let day_delta = days_between(start.local_date(), date_prefix(recurrence_id)?)?;
    remove_properties(
        &mut event,
        &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"],
    );
    set_property_value(&mut event, "DTSTART", recurrence_id)?;
    set_property_value(
        &mut event,
        "DTSTAMP",
        &IcalTime::Utc(Timestamp::now()).to_value(),
    )?;
    if let Some(end) = time_property(&event, "DTEND")? {
        set_time_property(&mut event, "DTEND", &end.shift_days(day_delta)?)?;
    }
    start_line_for_recurrence(&mut event, start_line, recurrence_id, upcoming);
    Ok(event)
}

pub(super) fn start_line_for_recurrence<'a>(
    event: &mut IcalCst<'a>,
    mut start_line: ical::tree::line::IcalLine<'a>,
    recurrence_id: &str,
    upcoming: bool,
) {
    start_line.name.set("RECURRENCE-ID");
    start_line.value.set(&[recurrence_id]);
    start_line
        .params
        .retain(|parameter| !parameter.name.get().eq_ignore_ascii_case("RANGE"));
    if upcoming {
        start_line
            .params
            .push(ical::tree::param::node::IcalParamNode::parse(
                "RANGE=THISANDFUTURE",
            ));
    }
    event.push_line(start_line);
}

pub(super) fn set_recurrence_range(
    event: &mut IcalCst<'_>,
    upcoming: bool,
) -> Result<(), CalendarError> {
    let line = event
        .items
        .iter_mut()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("RECURRENCE-ID") => {
                Some(line)
            }
            _ => None,
        })
        .ok_or_else(|| CalendarError::Invalid("exception is missing RECURRENCE-ID".into()))?;
    line.params
        .retain(|parameter| !parameter.name.get().eq_ignore_ascii_case("RANGE"));
    if upcoming {
        line.params
            .push(ical::tree::param::node::IcalParamNode::parse(
                "RANGE=THISANDFUTURE",
            ));
    }
    Ok(())
}

pub(super) fn add_exdate(
    master: &mut IcalCst<'_>,
    recurrence_id: &str,
) -> Result<(), CalendarError> {
    if master.items.iter().any(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("EXDATE") => line
            .value
            .decode_list()
            .iter()
            .any(|value| value == recurrence_id),
        _ => false,
    }) {
        return Ok(());
    }
    let mut line = master
        .items
        .iter()
        .find_map(|item| match item {
            IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("DTSTART") => {
                Some(line.clone())
            }
            _ => None,
        })
        .ok_or_else(|| CalendarError::Invalid("recurring event has no DTSTART".into()))?;
    line.name.set("EXDATE");
    line.value.set(&[recurrence_id]);
    master.push_line(line);
    Ok(())
}
