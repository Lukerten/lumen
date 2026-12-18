use calendar::{Date, agenda_in_calendars};

use super::*;

pub(super) fn agenda_for_calendars(
    root: &std::path::Path,
    config_path: &std::path::Path,
    date: Date,
    included: &[String],
    excluded: &[String],
) -> Result<calendar::AgendaResult, Box<dyn Error>> {
    let discovery = load_calendars(root, config_path)?;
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
    let selected = discovery.calendars.iter().filter(|calendar| {
        (included.is_empty() || included.contains(&calendar.id))
            && !excluded.contains(&calendar.id)
            && calendar.visible
    });
    let mut result = agenda_in_calendars(selected, date)?;
    let mut warnings = discovery.warnings;
    warnings.append(&mut result.warnings);
    result.warnings = warnings;
    Ok(result)
}
