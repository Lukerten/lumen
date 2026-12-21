mod control;
mod service;

use control::RuntimeControl;
use dbus::{OBJECT_PATH, SERVICE, control::ControlProxy};
use notify::notification_config_path;
use service::Notifications;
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

#[derive(Default)]
struct Args {
    verbose: bool,
    client: bool,
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let mut options = Args::default();
    for arg in args {
        match arg.as_str() {
            "--verbose" | "-v" => options.verbose = true,
            "--client" => options.client = true,
            _ => {
                return Err(format!(
                    "unknown argument: {arg}\nusage: notifyd [--verbose] [--client]"
                ));
            }
        }
    }
    Ok(options)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = parse_args(std::env::args().skip(1)).map_err(std::io::Error::other)?;
    VERBOSE.store(args.verbose, Ordering::Relaxed);
    if args.client {
        let connection = Connection::session().await?;
        let proxy = ControlProxy::new(&connection).await?;
        let mut history_revision = 0;
        proxy
            .watch_updates(async |connected| {
                if !connected {
                    history_revision = 0;
                    println!(r#"{{"type":"disconnected"}}"#);
                    return Ok(());
                }
                let (snapshot, revision) = proxy.get_live_snapshot(history_revision).await?;
                println!("{snapshot}");
                history_revision = revision;
                Ok(())
            })
            .await?;
        return Ok(());
    }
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
        service.subscribe(),
    ));
    connection.request_name(SERVICE).await?;
    verbose_log(format_args!("owning {SERVICE}"));
    pending::<()>().await;
    Ok(())
}

#[cfg(test)]
mod tests;
