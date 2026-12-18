use std::{
    error::Error,
    io::{self, IsTerminal, Write},
    path::Path,
};

use calendar::{RecurrenceScope, load_calendars};

use super::{args::ScopeArg, output::print_warnings};

pub(super) fn is_interactive() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

pub(super) fn invalid_input(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.to_owned())
}

pub(super) fn parse_reminders(values: Vec<String>) -> io::Result<Vec<u32>> {
    values
        .into_iter()
        .map(|value| {
            let (number, unit) = value.split_at(
                value
                    .find(|character: char| !character.is_ascii_digit())
                    .unwrap_or(value.len()),
            );
            let number = number.parse::<u32>().map_err(|_| {
                invalid_input("reminder offset must be a positive number followed by s, m, h, or d")
            })?;
            let scale = match unit {
                "s" => 1,
                "m" => 60,
                "h" => 3600,
                "d" => 86400,
                _ => return Err(invalid_input("reminder offset must use s, m, h, or d")),
            };
            number
                .checked_mul(scale)
                .filter(|seconds| *seconds > 0)
                .ok_or_else(|| invalid_input("reminder offset is zero or too large"))
        })
        .collect()
}

pub(super) fn required_value(
    value: Option<String>,
    label: &str,
    interactive: bool,
) -> io::Result<String> {
    match value {
        Some(value) if !value.trim().is_empty() => Ok(value),
        Some(_) => Err(invalid_input(&format!("{label} must not be empty"))),
        None if interactive => prompt_value(&format!("{label}: ")),
        None => Err(invalid_input(&format!(
            "--{label} is required outside an interactive terminal"
        ))),
    }
}

pub(super) fn prompt_value(label: &str) -> io::Result<String> {
    eprint!("{label}");
    io::stderr().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(invalid_input("a value is required"));
    }
    Ok(value)
}

pub(super) fn prompt_yes_no(question: &str) -> io::Result<bool> {
    eprint!("{question}");
    io::stderr().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

pub(super) fn confirm_deletion(uid: &str) -> Result<(), Box<dyn Error>> {
    if !is_interactive() {
        return Err(invalid_input("non-interactive deletion requires --yes").into());
    }
    if !prompt_yes_no(&format!("Delete event {uid}? [y/N] "))? {
        return Err(invalid_input("deletion cancelled").into());
    }
    Ok(())
}

pub(super) fn prompt_calendar(root: &Path, config_path: &Path) -> Result<String, Box<dyn Error>> {
    let result = load_calendars(root, config_path)?;
    print_warnings(&result.warnings);
    let visible = result
        .calendars
        .into_iter()
        .filter(|calendar| calendar.visible)
        .collect::<Vec<_>>();
    if visible.is_empty() {
        return Err(invalid_input("no visible calendars were discovered").into());
    }
    eprintln!("Select a calendar by ID:");
    for calendar in visible {
        eprintln!("  {} — {}", calendar.id, calendar.display_name);
    }
    Ok(prompt_value("Calendar ID: ")?)
}

pub(super) fn mutation_scope(
    recurring: bool,
    supplied: Option<ScopeArg>,
) -> Result<Option<RecurrenceScope>, Box<dyn Error>> {
    if !recurring {
        if supplied.is_some() {
            return Err(invalid_input("--scope only applies to recurring events").into());
        }
        return Ok(None);
    }
    let scope = match supplied {
        Some(scope) => scope,
        None if is_interactive() => loop {
            let value = prompt_value("Scope (all, upcoming, instance): ")?;
            match value.to_ascii_lowercase().as_str() {
                "all" => break ScopeArg::All,
                "upcoming" => break ScopeArg::Upcoming,
                "instance" => break ScopeArg::Instance,
                _ => eprintln!("Choose all, upcoming, or instance."),
            }
        },
        None => {
            return Err(invalid_input(
                "recurring event mutations require --scope all|upcoming|instance",
            )
            .into());
        }
    };
    Ok(Some(scope.into()))
}

pub(super) fn recurrence_id_for(
    scope: Option<RecurrenceScope>,
    supplied: Option<String>,
) -> Result<Option<String>, Box<dyn Error>> {
    if matches!(
        scope,
        Some(RecurrenceScope::Upcoming | RecurrenceScope::Instance)
    ) {
        match supplied {
            Some(value) if !value.trim().is_empty() => Ok(Some(value)),
            Some(_) => Err(invalid_input("--recurrence-id must not be empty").into()),
            None if is_interactive() => Ok(Some(prompt_value(
                "Original recurrence slot (YYYYMMDD or YYYYMMDDTHHMMSS): ",
            )?)),
            None => {
                Err(invalid_input("upcoming and instance scopes require --recurrence-id").into())
            }
        }
    } else if supplied.is_some() {
        Err(invalid_input("--recurrence-id is only valid with upcoming or instance scope").into())
    } else {
        Ok(None)
    }
}
