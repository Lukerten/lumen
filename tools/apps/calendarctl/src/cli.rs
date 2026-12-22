use std::{
    error::Error,
    io,
    path::{Path, PathBuf},
};

use calendar::{
    CalendarFilter, CalendarPaths, CalendarPreferencePatch, DateRange, EventDraft, EventPatch,
    ReminderPatch, add_event, agenda_in_calendars, calendar_event_details, delete_event,
    edit_event, event_is_recurring, events_in_calendars, load_calendars, move_event,
    reorder_calendars, update_preferences,
};
use clap::Parser;

mod args;
mod interactive;
mod output;

use args::{Args, CalendarCommand, Command, EventCommand};
use interactive::{
    confirm_deletion, invalid_input, is_interactive, mutation_scope, parse_reminders,
    prompt_calendar, prompt_yes_no, recurrence_id_for, required_value,
};
use output::{
    AgendaOutput, CalendarsOutput, EventsOutput, cli_error, print_warnings, write_human_agenda,
    write_json,
};

pub(super) fn run() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let CalendarPaths {
        root,
        config: config_path,
    } = calendar_paths(args.root, args.config)?;

    match args.command {
        Command::Agenda {
            date,
            include_calendars,
            exclude_calendars,
            human,
        } => {
            let discovery = load_calendars(&root, &config_path)?;
            let filter = CalendarFilter {
                include: include_calendars,
                exclude: exclude_calendars,
                include_hidden: false,
            };
            let result =
                agenda_in_calendars(&discovery.calendars, date, &filter).map_err(cli_error)?;
            print_warnings(&discovery.warnings);
            print_warnings(&result.warnings);
            if human {
                write_human_agenda(&result.days)?;
            } else {
                write_json(&AgendaOutput { days: result.days })?;
            }
        }
        Command::Calendars {
            command: CalendarCommand::List,
        } => {
            write_calendars(&root, &config_path)?;
        }
        Command::Calendars {
            command: CalendarCommand::Set(set),
        } => {
            let visible = match (set.visible, set.hidden) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            };
            let patch = CalendarPreferencePatch {
                name: set.name,
                reset_name: set.reset_name,
                visible,
                color: set.color,
                reset_color: set.reset_color,
            };
            if patch.is_empty() {
                return Err(
                    invalid_input("calendars set requires at least one setting to change").into(),
                );
            }
            update_preferences(&root, &config_path, &set.calendar, patch).map_err(cli_error)?;
            write_calendars(&root, &config_path)?;
        }
        Command::Calendars {
            command: CalendarCommand::Reorder(order),
        } => {
            reorder_calendars(&root, &config_path, &order.calendars).map_err(cli_error)?;
            write_calendars(&root, &config_path)?;
        }
        Command::Events {
            command: EventCommand::List(list),
        } => {
            let range =
                DateRange::new(list.from, list.to.unwrap_or(list.from)).map_err(cli_error)?;
            let discovery = load_calendars(&root, &config_path)?;
            let filter = CalendarFilter {
                include: list.calendars,
                exclude: Vec::new(),
                include_hidden: list.include_hidden,
            };
            let result =
                events_in_calendars(&discovery.calendars, range, &filter).map_err(cli_error)?;
            print_warnings(&discovery.warnings);
            print_warnings(&result.warnings);
            write_json(&EventsOutput {
                events: result.events,
            })?;
        }
        Command::Events {
            command: EventCommand::Show { calendar, uid },
        } => {
            let discovery = load_calendars(&root, &config_path)?;
            let result =
                calendar_event_details(&discovery.calendars, &calendar, &uid).map_err(cli_error)?;
            print_warnings(&discovery.warnings);
            print_warnings(&result.warnings);
            let details = result.details.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("event UID {uid:?} not found in calendar {calendar:?}"),
                )
            })?;
            write_json(&details)?;
        }
        Command::Events {
            command: EventCommand::Add(add),
        } => {
            let interactive = is_interactive();
            let calendar = match add.calendar {
                Some(calendar) => calendar,
                None if interactive => prompt_calendar(&root, &config_path)?,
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
                        frequency: frequency.into(),
                        interval: add.interval,
                        weekdays: add.weekdays.into_iter().map(Into::into).collect(),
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
            )
            .map_err(cli_error)?;
            print_warnings(&result.warnings);
            write_json(&result)?;
        }
        Command::Events {
            command: EventCommand::Edit(edit),
        } => {
            let recurring =
                event_is_recurring(&root, &edit.calendar, &edit.uid).map_err(cli_error)?;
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
            if patch.is_empty() {
                return Err(invalid_input("edit requires at least one changed field").into());
            }
            let result = edit_event(
                &root,
                &edit.calendar,
                &edit.uid,
                recurrence_id.as_deref(),
                scope,
                &patch,
            )
            .map_err(cli_error)?;
            print_warnings(&result.warnings);
            write_json(&result)?;
        }
        Command::Events {
            command: EventCommand::Move(movement),
        } => {
            let recurring =
                event_is_recurring(&root, &movement.calendar, &movement.uid).map_err(cli_error)?;
            let scope = mutation_scope(recurring, movement.scope)?;
            let recurrence_id = recurrence_id_for(scope, movement.recurrence_id)?;
            let patch = EventPatch {
                start: Some(movement.start.clone()),
                end: movement.end.clone(),
                ..EventPatch::default()
            };
            let result = move_event(
                &root,
                &movement.calendar,
                movement.target_calendar.as_deref(),
                &movement.uid,
                recurrence_id.as_deref(),
                scope,
                &patch,
            )
            .map_err(cli_error)?;
            print_warnings(&result.warnings);
            write_json(&result)?;
        }
        Command::Events {
            command: EventCommand::Delete(delete),
        } => {
            let recurring =
                event_is_recurring(&root, &delete.calendar, &delete.uid).map_err(cli_error)?;
            let scope = mutation_scope(recurring, delete.scope)?;
            let recurrence_id = recurrence_id_for(scope, delete.recurrence_id)?;
            if !delete.yes {
                confirm_deletion(&delete.uid)?;
            }
            let result = delete_event(
                &root,
                &delete.calendar,
                &delete.uid,
                recurrence_id.as_deref(),
                scope,
            )
            .map_err(cli_error)?;
            print_warnings(&result.warnings);
            write_json(&result)?;
        }
    }
    Ok(())
}

fn write_calendars(root: &Path, config_path: &Path) -> Result<(), Box<dyn Error>> {
    let result = load_calendars(root, config_path)?;
    print_warnings(&result.warnings);
    write_json(&CalendarsOutput {
        calendars: result.calendars,
    })
}

fn calendar_paths(root: Option<PathBuf>, config: Option<PathBuf>) -> io::Result<CalendarPaths> {
    if let (Some(root), Some(config)) = (&root, &config) {
        return Ok(CalendarPaths {
            root: root.clone(),
            config: config.clone(),
        });
    }
    let defaults = CalendarPaths::from_env()?;
    Ok(CalendarPaths {
        root: root.unwrap_or(defaults.root),
        config: config.unwrap_or(defaults.config),
    })
}
