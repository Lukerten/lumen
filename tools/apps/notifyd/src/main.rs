mod control;
mod owners;
mod service;

use control::RuntimeControl;
use notify::notification_config_path;
use service::{Notifications, OBJECT_PATH};
use std::{
    fmt,
    future::pending,
    sync::atomic::{AtomicBool, Ordering},
};
use zbus::Connection;

static VERBOSE: AtomicBool = AtomicBool::new(false);

fn verbose_log(message: fmt::Arguments<'_>) {
    if VERBOSE.load(Ordering::Relaxed) {
        eprintln!("notifyd: {message}");
    }
}

fn parse_verbose_flag(args: impl IntoIterator<Item = String>) -> Result<bool, String> {
    let mut verbose = false;
    for arg in args {
        match arg.as_str() {
            "--verbose" | "-v" => verbose = true,
            _ => {
                return Err(format!(
                    "unknown argument: {arg}\nusage: notifyd [--verbose]"
                ));
            }
        }
    }
    Ok(verbose)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let verbose = parse_verbose_flag(std::env::args().skip(1)).map_err(std::io::Error::other)?;
    VERBOSE.store(verbose, Ordering::Relaxed);
    verbose_log(format_args!("starting"));

    let service = Notifications::new(notification_config_path()?)?;
    let connection = Connection::session().await?;
    connection
        .object_server()
        .at(OBJECT_PATH, service.clone())
        .await?;
    connection
        .object_server()
        .at(
            OBJECT_PATH,
            RuntimeControl::new(service.clone(), connection.clone()),
        )
        .await?;
    tokio::spawn(control::broadcast_state_changes(
        connection.clone(),
        service.clone(),
        service.subscribe(),
    ));
    let owner_changes = owners::subscribe_to_owner_changes(&connection).await?;
    tokio::spawn(owners::remove_disconnected_senders(
        connection.clone(),
        service.clone(),
        owner_changes,
    ));
    connection
        .request_name("org.freedesktop.Notifications")
        .await?;
    verbose_log(format_args!("owning org.freedesktop.Notifications"));
    pending::<()>().await;
    Ok(())
}

#[cfg(test)]
mod tests;
