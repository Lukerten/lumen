use std::{error::Error, io, path::PathBuf};

use calendar::{
    CalendarPreferencePatch, DateRange, EventDraft, EventPatch, RecurrenceScope, ReminderPatch,
    add_event, apply_preferences, calendar_event_details, delete_event, discover_calendars,
    edit_event, event_is_recurring, events_in_calendars, move_event, reorder_calendars,
    update_preferences,
};
use clap::Parser;

mod agenda;
mod args;
mod interactive;
mod output;

use agenda::agenda_for_calendars;
use args::*;
use interactive::*;
use output::*;

pub(super) fn run() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let root = match args.root {
        Some(root) => root,
        None => {
            let home = std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
            PathBuf::from(home).join("Calendars")
        }
    };
    let config_path = calendar_config_path(args.config)?;

    match args.command {
        Command::Agenda {
            date,
            include_calendars,
            exclude_calendars,
            human,
        } => {
            let result = agenda_for_calendars(
                &root,
                &config_path,
                date,
                &include_calendars,
                &exclude_calendars,
            )?;
            print_warnings(result.warnings);
            if human {
                write_human_agenda(&result.days)?;
            } else {
                write_json(&AgendaOutput { days: result.days })?;
            }
        }
        Command::Calendars {
            command: CalendarCommand::List,
        } => {
            let mut result = discover_calendars(&root)?;
            result
                .warnings
                .extend(apply_preferences(&mut result.calendars, &config_path)?);
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::Calendars {
            command: CalendarCommand::Set(set),
        } => {
            let visible = match (set.visible, set.hidden) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            };
            if set.name.is_none()
                && !set.reset_name
                && visible.is_none()
                && set.color.is_none()
                && !set.reset_color
            {
                return Err(
                    invalid_input("calendars set requires at least one setting to change").into(),
                );
            }
            update_preferences(
                &root,
                &config_path,
                &set.calendar,
                CalendarPreferencePatch {
                    name: set.name,
                    reset_name: set.reset_name,
                    visible,
                    color: set.color,
                    reset_color: set.reset_color,
                },
            )?;
            let mut result = discover_calendars(&root)?;
            result
                .warnings
                .extend(apply_preferences(&mut result.calendars, &config_path)?);
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::Calendars {
            command: CalendarCommand::Reorder(order),
        } => {
            reorder_calendars(&root, &config_path, &order.calendars)?;
            let mut result = discover_calendars(&root)?;
            result
                .warnings
                .extend(apply_preferences(&mut result.calendars, &config_path)?);
            print_warnings(result.warnings);
            write_json(&CalendarsOutput {
                calendars: result.calendars,
            })?;
        }
        Command::List(list) => {
            let range = DateRange::new(list.from, list.to.unwrap_or(list.from))?;
            let result = events_in_calendars(&root, range, &list.calendars)?;
            print_warnings(result.warnings);
            write_json(&EventsOutput {
                events: result.events,
            })?;
        }
        Command::Show { calendar, uid } => {
            let result = calendar_event_details(&root, &calendar, &uid)?;
            print_warnings(result.warnings);
            let details = result.details.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("event UID {uid:?} not found in calendar {calendar:?}"),
                )
            })?;
            write_json(&details)?;
        }
        Command::Add(add) => {
            let interactive = is_interactive();
            let calendar = match add.calendar {
                Some(calendar) => calendar,
                None if interactive => prompt_calendar(&root)?,
                None => {
                    return Err(invalid_input(
                        "--calendar is required outside an interactive terminal",
                    )
                    .into());
                }
            };
            let uid = match add.uid {
                Some(uid) => uid,
                None if interactive => uuid::Uuid::new_v4().to_string(),
                None => {
                    return Err(
                        invalid_input("--uid is required outside an interactive terminal").into(),
                    );
                }
            };
            let title = required_value(add.title, "title", interactive)?;
            let start = required_value(add.start, "start", interactive)?;
            let end = required_value(add.end, "end", interactive)?;
            let all_day = if add.all_day {
                true
            } else if interactive {
                prompt_yes_no("All-day event? [y/N] ")?
            } else {
                false
            };
            let result = add_event(
                &root,
                &calendar,
                &EventDraft {
                    uid,
                    summary: title,
                    start,
                    end,
                    all_day,
                    description: add.description,
                    location: add.location,
                    recurrence: add.frequency.map(|frequency| calendar::RecurrenceRule {
                        frequency: frequency.as_rule().to_owned(),
                        interval: add.interval,
                        weekdays: add
                            .weekdays
                            .into_iter()
                            .map(|day| day.as_rule().to_owned())
                            .collect(),
                        until: add.until,
                        count: add.count,
                    }),
                    reminders: if add.reminders.is_empty() {
                        None
                    } else {
                        Some(parse_reminders(add.reminders)?)
                    },
                    no_reminder: add.no_reminder,
                },
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Edit(edit) => {
            let recurring = event_is_recurring(&root, &edit.calendar, &edit.uid)?;
            let scope = mutation_scope(recurring, edit.scope)?;
            let recurrence_id = recurrence_id_for(scope, edit.recurrence_id)?;
            let start = match (edit.start_date, edit.start_time) {
                (Some(date), Some(time)) => Some(format!("{date}T{time}")),
                (None, None) => None,
                _ => {
                    return Err(invalid_input(
                        "--start-date and --start-time must be provided together",
                    )
                    .into());
                }
            };
            let end = match (edit.end_date, edit.end_time) {
                (Some(date), Some(time)) => Some(format!("{date}T{time}")),
                (None, None) => None,
                _ => {
                    return Err(invalid_input(
                        "--end-date and --end-time must be provided together",
                    )
                    .into());
                }
            };
            if end.is_some() && start.is_none() {
                return Err(invalid_input("an end date/time requires a start date/time").into());
            }
            let patch = EventPatch {
                start,
                end,
                summary: edit.title,
                description: if edit.clear_description {
                    Some(None)
                } else {
                    edit.description.map(Some)
                },
                location: if edit.clear_location {
                    Some(None)
                } else {
                    edit.location.map(Some)
                },
                reminders: if edit.no_reminder {
                    Some(ReminderPatch::None)
                } else if edit.reminders.is_empty() {
                    None
                } else {
                    Some(ReminderPatch::Set(parse_reminders(edit.reminders)?))
                },
            };
            if patch.summary.is_none()
                && patch.start.is_none()
                && patch.end.is_none()
                && patch.description.is_none()
                && patch.location.is_none()
                && patch.reminders.is_none()
            {
                return Err(invalid_input("edit requires at least one changed field").into());
            }
            let result = edit_event(
                &root,
                &edit.calendar,
                &edit.uid,
                recurrence_id.as_deref(),
                scope,
                &patch,
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Move(movement) => {
            let recurring = event_is_recurring(&root, &movement.calendar, &movement.uid)?;
            let scope = mutation_scope(recurring, movement.scope)?;
            let recurrence_id = recurrence_id_for(scope, movement.recurrence_id)?;
            let result = move_event(
                &root,
                &movement.calendar,
                movement.target_calendar.as_deref(),
                &movement.uid,
                recurrence_id.as_deref(),
                scope,
                &movement.start,
                movement.end.as_deref(),
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
        Command::Delete(delete) => {
            let interactive = is_interactive();
            if interactive {
                if !prompt_yes_no(&format!("Delete event {}? [y/N] ", delete.uid))? {
                    return Err(invalid_input("deletion cancelled").into());
                }
            } else if !delete.yes {
                return Err(invalid_input("non-interactive deletion requires --yes").into());
            }
            let recurring = event_is_recurring(&root, &delete.calendar, &delete.uid)?;
            let scope = mutation_scope(recurring, delete.scope)?;
            let recurrence_id = recurrence_id_for(scope, delete.recurrence_id)?;
            let result = delete_event(
                &root,
                &delete.calendar,
                &delete.uid,
                recurrence_id.as_deref(),
                scope,
            )?;
            print_warnings(result.warnings.clone());
            write_json(&result)?;
        }
    }
    Ok(())
}

fn calendar_config_path(override_path: Option<PathBuf>) -> io::Result<PathBuf> {
    if let Some(path) = override_path {
        return Ok(path);
    }
    let config_home = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(path) if !path.is_empty() => PathBuf::from(path),
        _ => {
            let home = std::env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?;
            PathBuf::from(home).join(".config")
        }
    };
    Ok(config_home.join("lumen/calendar.yaml"))
}
