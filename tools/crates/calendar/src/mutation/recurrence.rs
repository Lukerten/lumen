use ical::recur::IcalRecurDateTime;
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
    recurrence_id: OccurrenceId,
) -> Option<usize> {
    calendar.items.iter().enumerate().find_map(|(index, item)| {
        let IcalItem::Component(component) = item else {
            return None;
        };
        (is_event(component)
            && event_uid(component).as_deref() == Some(uid)
            && property_value(component, "RECURRENCE-ID")
                .is_some_and(|value| recurrence_id.matches(&value)))
        .then_some(index)
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct OccurrenceId {
    value: IcalRecurDateTime,
    date: bool,
    utc: bool,
}

impl OccurrenceId {
    fn parse(value: &str) -> Result<Self, CalendarError> {
        let date = value.len() == 8;
        let utc = value.ends_with(['Z', 'z']);
        let parsed = IcalRecurDateTime::parse(value)
            .map_err(|_| CalendarError::Invalid(format!("invalid recurrence ID {value:?}")))?;
        Ok(Self {
            value: parsed,
            date,
            utc,
        })
    }

    fn text(self) -> String {
        if self.date {
            format!(
                "{:04}{:02}{:02}",
                self.value.year, self.value.month, self.value.day
            )
        } else {
            format!(
                "{:04}{:02}{:02}T{:02}{:02}{:02}{}",
                self.value.year,
                self.value.month,
                self.value.day,
                self.value.hour,
                self.value.minute,
                self.value.second,
                if self.utc { "Z" } else { "" }
            )
        }
    }

    fn matches(self, value: &str) -> bool {
        Self::parse(value).is_ok_and(|other| self == other)
    }

    pub(super) fn validate_shape(self, start: &IcalTime) -> Result<(), CalendarError> {
        if self.date == matches!(start, IcalTime::Date(_)) {
            Ok(())
        } else {
            Err(CalendarError::Invalid(
                "recurrence ID does not match the event's date/time shape".into(),
            ))
        }
    }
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
) -> Result<SelectedScope, CalendarError> {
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
            Ok(SelectedScope::Upcoming(OccurrenceId::parse(id)?))
        }
        (RecurrenceScope::Instance, Some(id)) if !id.trim().is_empty() => {
            Ok(SelectedScope::Instance(OccurrenceId::parse(id)?))
        }
        (RecurrenceScope::Upcoming | RecurrenceScope::Instance, _) => {
            Err(CalendarError::MissingRecurrenceId)
        }
    }
}

pub(super) fn clone_exception(
    master: &IcalCst<'_>,
    recurrence_id: OccurrenceId,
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
    recurrence_id.validate_shape(&start)?;
    let day_delta = days_between(start.local_date(), date_prefix(&recurrence_id.text())?)?;
    remove_properties(
        &mut event,
        &["RRULE", "RDATE", "EXDATE", "EXRULE", "RECURRENCE-ID"],
    );
    set_property_value(&mut event, "DTSTART", &recurrence_id.text())?;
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
    recurrence_id: OccurrenceId,
    upcoming: bool,
) {
    start_line.name.set("RECURRENCE-ID");
    let recurrence_id = recurrence_id.text();
    start_line.value.set(&[recurrence_id.as_str()]);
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
    recurrence_id: OccurrenceId,
) -> Result<(), CalendarError> {
    if master.items.iter().any(|item| match item {
        IcalItem::Prop(line) if line.name.get().eq_ignore_ascii_case("EXDATE") => line
            .value
            .decode_list()
            .iter()
            .any(|value| recurrence_id.matches(value)),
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
    line.value.set(&[&recurrence_id.text()]);
    master.push_line(line);
    Ok(())
}
