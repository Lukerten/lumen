use std::collections::BTreeMap;

use ical::{
    component::IcalComponent,
    recur::{
        IcalRecurDateTime,
        instant::{IcalRecurInstant, IcalRecurTimeline},
        set::IcalRecurOverride,
    },
    tz::IcalTz,
};

use crate::{
    model::ReminderSettings,
    source::{is_cancelled, property_text, property_true, reminder_settings, timezone_id},
};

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

pub(crate) struct Series<'a> {
    pub(crate) uid: &'a str,
    pub(crate) master: &'a IcalComponent<'a>,
    pub(crate) timeline: IcalRecurTimeline,
    pub(crate) overrides: Vec<EventOverride<'a>>,
    pub(crate) recurring: bool,
    pub(crate) timezone: Option<String>,
}

pub(crate) struct ResolvedOccurrence<'series, 'calendar> {
    series: &'series Series<'calendar>,
    pub(crate) occurrence: IcalRecurInstant,
    pub(crate) override_info: Option<&'series EventOverride<'calendar>>,
}

impl ResolvedOccurrence<'_, '_> {
    pub(crate) fn title(&self) -> &str {
        self.series.title_for(self.override_info)
    }

    pub(crate) fn timezone(&self) -> Option<&str> {
        self.series.timezone_for(self.override_info)
    }

    pub(crate) fn zone<'z>(&self, zones: &'z [IcalTz]) -> Option<&'z IcalTz> {
        self.series.zone_for(self.override_info, zones)
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.override_info.is_some_and(|item| item.cancelled)
    }

    pub(crate) fn no_reminder(&self) -> bool {
        self.override_info.is_some_and(|item| item.no_reminder)
    }

    pub(crate) fn has_alarms(&self) -> bool {
        self.override_info.is_some_and(|item| item.has_alarms)
    }

    pub(crate) fn reminders(&self) -> ReminderSettings {
        self.override_info.map_or_else(
            || reminder_settings(self.series.master),
            |item| item.reminders.clone(),
        )
    }
}

impl<'a> Series<'a> {
    pub(crate) fn title_for<'b>(&'b self, override_info: Option<&'b EventOverride<'a>>) -> &'b str {
        override_info
            .and_then(|item| item.title.as_deref())
            .or_else(|| property_text(self.master, "SUMMARY"))
            .unwrap_or("(untitled event)")
    }

    pub(crate) fn timezone_for<'b>(
        &'b self,
        override_info: Option<&'b EventOverride<'a>>,
    ) -> Option<&'b str> {
        override_info
            .and_then(|item| item.timezone.as_deref())
            .or(self.timezone.as_deref())
    }

    pub(crate) fn zone_for<'b, 'z>(
        &'b self,
        override_info: Option<&'b EventOverride<'a>>,
        zones: &'z [IcalTz],
    ) -> Option<&'z IcalTz> {
        self.timezone_for(override_info)
            .and_then(|id| zones.iter().find(|zone| zone.id == id))
    }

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

    pub(crate) fn occurrences(
        &self,
        from: i64,
        until: i64,
    ) -> impl Iterator<Item = ResolvedOccurrence<'_, 'a>> + '_ {
        self.timeline.expand(from, until).map(|occurrence| {
            let override_info = self.override_for(occurrence.id);
            ResolvedOccurrence {
                series: self,
                occurrence,
                override_info,
            }
        })
    }
}

pub(crate) fn series_in<'a>(
    components: &'a [IcalComponent<'a>],
    zones: &[IcalTz],
    warnings: &mut Vec<String>,
) -> Vec<Series<'a>> {
    let mut masters = BTreeMap::new();
    for component in components {
        if &*component.name != "VEVENT" || has_property(component, "RECURRENCE-ID") {
            continue;
        }
        if let Some(uid) = property_text(component, "UID") {
            masters.entry(uid).or_insert(component);
        }
    }
    masters
        .into_iter()
        .filter(|(_, master)| !is_cancelled(master))
        .map(|(uid, master)| series_for(components, zones, uid, master, warnings))
        .collect()
}

fn series_for<'a>(
    components: &'a [IcalComponent<'a>],
    zones: &[IcalTz],
    uid: &'a str,
    master: &'a IcalComponent<'a>,
    warnings: &mut Vec<String>,
) -> Series<'a> {
    let timeline = IcalRecurTimeline::of_uid(components, uid, zones);
    let mut overrides = Vec::new();
    for component in components.iter().filter(|component| {
        &*component.name == "VEVENT"
            && property_text(component, "UID") == Some(uid)
            && has_property(component, "RECURRENCE-ID")
    }) {
        let Some(recurrence) =
            IcalRecurOverride::of_component(component, &timeline.set().zone, zones)
        else {
            warnings.push(format!("UID {uid}: invalid recurrence override"));
            continue;
        };
        overrides.push(EventOverride {
            recurrence,
            component,
            title: property_text(component, "SUMMARY").map(str::to_owned),
            timezone: timezone_id(component),
            cancelled: is_cancelled(component),
            has_alarms: has_alarms(component),
            no_reminder: property_true(component, "X-LUMEN-NO-REMINDER"),
            reminders: reminder_settings(component),
        });
    }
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

fn has_property(component: &IcalComponent<'_>, name: &str) -> bool {
    component
        .props
        .iter()
        .any(|property| &*property.name == name)
}

pub(crate) fn has_alarms(component: &IcalComponent<'_>) -> bool {
    component
        .components
        .iter()
        .any(|child| &*child.name == "VALARM")
}
