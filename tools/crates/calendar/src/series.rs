//! One recurring event (or a single event) with its overrides, expanded once and shared by
//! event listing and reminders.

use std::collections::BTreeMap;

use ical::{
    component::IcalComponent,
    recur::{IcalRecurDateTime, instant::IcalRecurTimeline, set::IcalRecurOverride},
    tz::IcalTz,
};

use crate::{
    model::ReminderSettings,
    source::{is_cancelled, property_text, property_true, reminder_settings, timezone_id},
};

/// A `RECURRENCE-ID` component that changes or removes some occurrences of a series.
pub(crate) struct EventOverride<'a> {
    pub(crate) recurrence: IcalRecurOverride,
    pub(crate) component: &'a IcalComponent<'a>,
    pub(crate) title: Option<String>,
    pub(crate) timezone: Option<String>,
    pub(crate) cancelled: bool,
    pub(crate) has_alarms: bool,
    pub(crate) no_reminder: bool,
    pub(crate) reminders: ReminderSettings,
}

/// A master event, its occurrence timeline and its overrides.
pub(crate) struct Series<'a> {
    pub(crate) uid: &'a str,
    pub(crate) master: &'a IcalComponent<'a>,
    pub(crate) timeline: IcalRecurTimeline,
    pub(crate) overrides: Vec<EventOverride<'a>>,
    /// Whether the master has RRULE or RDATE, so occurrences carry a recurrence ID.
    pub(crate) recurring: bool,
    pub(crate) timezone: Option<String>,
}

impl<'a> Series<'a> {
    /// The override that applies to `occurrence`: an exact `RECURRENCE-ID` match, or else the
    /// latest `RANGE=THISANDFUTURE` override that starts before it.
    pub(crate) fn override_for(&self, occurrence: IcalRecurDateTime) -> Option<&EventOverride<'a>> {
        self.overrides
            .iter()
            .find(|item| item.recurrence.id == occurrence)
            .or_else(|| {
                self.overrides
                    .iter()
                    .filter(|item| {
                        item.recurrence.this_and_future && item.recurrence.id < occurrence
                    })
                    .max_by_key(|item| item.recurrence.id)
            })
    }
}

/// Every non-cancelled series in `components`, ordered by UID. When a UID has several masters
/// the first one wins.
pub(crate) fn series_in<'a>(
    components: &'a [IcalComponent<'a>],
    zones: &[IcalTz],
) -> Vec<Series<'a>> {
    let mut masters = BTreeMap::new();
    for component in components {
        if &*component.name != "VEVENT" || property_text(component, "RECURRENCE-ID").is_some() {
            continue;
        }
        if let Some(uid) = property_text(component, "UID") {
            masters.entry(uid).or_insert(component);
        }
    }
    masters
        .into_iter()
        .filter(|(_, master)| !is_cancelled(master))
        .map(|(uid, master)| series_for(components, zones, uid, master))
        .collect()
}

fn series_for<'a>(
    components: &'a [IcalComponent<'a>],
    zones: &[IcalTz],
    uid: &'a str,
    master: &'a IcalComponent<'a>,
) -> Series<'a> {
    let timeline = IcalRecurTimeline::of_uid(components, uid, zones);
    let overrides = components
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
                timezone: timezone_id(component),
                cancelled: is_cancelled(component),
                has_alarms: has_alarms(component),
                no_reminder: property_true(component, "X-LUMEN-NO-REMINDER"),
                reminders: reminder_settings(component),
            })
        })
        .collect();
    Series {
        uid,
        master,
        timeline,
        overrides,
        recurring: master
            .props
            .iter()
            .any(|property| matches!(&*property.name, "RRULE" | "RDATE")),
        timezone: timezone_id(master),
    }
}

pub(crate) fn has_alarms(component: &IcalComponent<'_>) -> bool {
    component
        .components
        .iter()
        .any(|child| &*child.name == "VALARM")
}
