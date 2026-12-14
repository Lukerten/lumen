use calendar::{Date, agenda_in_range};

use super::*;

pub(super) fn agenda_for_calendars(
    root: &std::path::Path,
    config_path: &std::path::Path,
    date: Date,
    included: &[String],
    excluded: &[String],
) -> Result<calendar::AgendaResult, Box<dyn Error>> {
    let mut discovery = discover_calendars(root)?;
    let mut warnings = discovery.warnings;
    warnings.extend(apply_preferences(&mut discovery.calendars, config_path)?);
    for id in included.iter().chain(excluded) {
        if !discovery
            .calendars
            .iter()
            .any(|calendar| calendar.id == *id)
        {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("calendar {id:?} not found"),
            )
            .into());
        }
    }
    let mut result = calendar::AgendaResult {
        warnings,
        ..Default::default()
    };
    for calendar in discovery.calendars.iter().filter(|calendar| {
        (included.is_empty() || included.contains(&calendar.id))
            && !excluded.contains(&calendar.id)
            && calendar.visible
    }) {
        let agenda = agenda_in_range(calendar.path(), date)?;
        result.warnings.extend(agenda.warnings);
        for (day, entries) in agenda.days {
            result.days.entry(day).or_default().extend(entries);
        }
    }
    Ok(result)
}
