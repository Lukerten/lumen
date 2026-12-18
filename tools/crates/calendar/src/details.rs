use std::{fs, path::Path};

use ical::tree::cst::IcalCst;

use crate::{
    DetailsResult, EventDetails,
    source::{collect_direct_ics_files, property_text, recurrence_rule, reminder_settings},
};

pub(crate) fn calendar_event_details(
    directory: &Path,
    uid: &str,
) -> Result<DetailsResult, std::io::Error> {
    let mut result = DetailsResult::default();
    for path in collect_direct_ics_files(directory)? {
        let contents = match fs::read(&path) {
            Ok(contents) => contents,
            Err(error) => {
                result.warnings.push(format!("{}: {error}", path.display()));
                continue;
            }
        };
        for parsed in IcalCst::parse_many(&contents) {
            let calendar = match parsed {
                Ok(calendar) => calendar,
                Err(error) => {
                    result.warnings.push(format!("{}: {error}", path.display()));
                    continue;
                }
            };
            let decoded = calendar.decode();
            let Some(component) = decoded.components.iter().find(|component| {
                &*component.name == "VEVENT"
                    && property_text(component, "UID") == Some(uid)
                    && property_text(component, "RECURRENCE-ID").is_none()
            }) else {
                continue;
            };
            result.details = Some(EventDetails {
                uid: uid.to_owned(),
                title: property_text(component, "SUMMARY").map(str::to_owned),
                description: property_text(component, "DESCRIPTION").map(str::to_owned),
                location: property_text(component, "LOCATION").map(str::to_owned),
                organizer: property_text(component, "ORGANIZER").map(str::to_owned),
                url: property_text(component, "URL").map(str::to_owned),
                status: property_text(component, "STATUS").map(str::to_owned),
                recurrence_rule: recurrence_rule(component),
                reminders: reminder_settings(component),
            });
            return Ok(result);
        }
    }
    Ok(result)
}
