use clap::{Parser, Subcommand, ValueEnum};
use futures_util::StreamExt;
use zbus::{Connection, Proxy};

const SERVICE: &str = "org.freedesktop.Notifications";
const OBJECT_PATH: &str = "/org/freedesktop/Notifications";
const CONTROL_INTERFACE: &str = "org.lumen.Notifications.Control1";

#[derive(Debug, Parser)]
#[command(version, about = "Control Lumen notification service")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Query or change Zen mode.
    Zen {
        #[arg(value_enum, default_value = "status")]
        mode: ZenCommand,
    },
    /// Print the current notification snapshot as JSON.
    Snapshot,
    /// Stream JSON snapshots as notification state changes.
    Watch,
    /// Acknowledge that a notification is now being presented.
    Presented {
        id: u32,
        #[arg(long, default_value_t = 5000)]
        default_timeout_ms: u32,
    },
    /// Keep notifications in the center without showing a popup.
    SeenInCenter {
        #[arg(required = true, value_name = "ID:GENERATION")]
        entries: Vec<String>,
    },
    /// Dismiss one or more notifications and add them to notification history.
    Dismiss {
        #[arg(required = true)]
        ids: Vec<u32>,
    },
    /// Clear one or more notifications from the center without adding them to history.
    Clear {
        #[arg(required = true)]
        ids: Vec<u32>,
    },
    /// Invoke an action on a notification.
    Action { id: u32, key: String },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ZenCommand {
    Status,
    Enable,
    Disable,
    Toggle,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let connection = Connection::session().await?;
    let proxy = Proxy::new(&connection, SERVICE, OBJECT_PATH, CONTROL_INTERFACE).await?;

    match args.command {
        Command::Zen {
            mode: ZenCommand::Status,
        } => {
            let enabled: bool = proxy.call("GetZen", &()).await?;
            println!("{}", if enabled { "enabled" } else { "disabled" });
        }
        Command::Zen {
            mode: ZenCommand::Enable,
        } => {
            let _: () = proxy.call("SetZen", &(true,)).await?;
        }
        Command::Zen {
            mode: ZenCommand::Disable,
        } => {
            let _: () = proxy.call("SetZen", &(false,)).await?;
        }
        Command::Zen {
            mode: ZenCommand::Toggle,
        } => {
            let _: () = proxy.call("ToggleZen", &()).await?;
        }
        Command::Snapshot => {
            let snapshot: String = proxy.call("GetSnapshot", &()).await?;
            println!("{snapshot}");
        }
        Command::Watch => {
            let mut changes = proxy.receive_signal("StateChanged").await?;
            let snapshot: String = proxy.call("GetSnapshot", &()).await?;
            println!("{snapshot}");
            while let Some(message) = changes.next().await {
                let snapshot: String = message.body().deserialize()?;
                println!("{snapshot}");
            }
        }
        Command::Presented {
            id,
            default_timeout_ms,
        } => {
            let _: () = proxy.call("Presented", &(id, default_timeout_ms)).await?;
        }
        Command::SeenInCenter { entries } => {
            let entries = entries
                .iter()
                .map(|entry| {
                    let (id, generation) = entry.split_once(':').ok_or("expected ID:GENERATION")?;
                    Ok((id.parse::<u32>()?, generation.parse::<u64>()?))
                })
                .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
            let _: () = proxy.call("SeenInCenter", &(entries,)).await?;
        }
        Command::Dismiss { ids } => {
            if let [id] = ids.as_slice() {
                let _: () = proxy.call("Dismiss", &(id,)).await?;
            } else {
                let _: () = proxy.call("DismissMany", &(ids,)).await?;
            }
        }
        Command::Clear { ids } => {
            if let [id] = ids.as_slice() {
                let _: () = proxy.call("Clear", &(id,)).await?;
            } else {
                let _: () = proxy.call("ClearMany", &(ids,)).await?;
            }
        }
        Command::Action { id, key } => {
            let _: () = proxy.call("InvokeAction", &(id, key)).await?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Args, Command, ZenCommand};
    use clap::Parser;

    #[test]
    fn zen_defaults_to_status_and_accepts_enable_disable() {
        assert!(matches!(
            Args::try_parse_from(["notifyctl", "zen"]).unwrap().command,
            Command::Zen {
                mode: ZenCommand::Status
            }
        ));
        assert!(matches!(
            Args::try_parse_from(["notifyctl", "zen", "enable"])
                .unwrap()
                .command,
            Command::Zen {
                mode: ZenCommand::Enable
            }
        ));
        assert!(matches!(
            Args::try_parse_from(["notifyctl", "zen", "disable"])
                .unwrap()
                .command,
            Command::Zen {
                mode: ZenCommand::Disable
            }
        ));
    }

    #[test]
    fn presented_accepts_a_configured_default_timeout() {
        assert!(matches!(
            Args::try_parse_from(["notifyctl", "presented", "7"])
                .unwrap()
                .command,
            Command::Presented {
                id: 7,
                default_timeout_ms: 5000
            }
        ));
        assert!(matches!(
            Args::try_parse_from([
                "notifyctl",
                "presented",
                "7",
                "--default-timeout-ms",
                "9000"
            ])
            .unwrap()
            .command,
            Command::Presented {
                id: 7,
                default_timeout_ms: 9000
            }
        ));
    }

    #[test]
    fn clear_accepts_multiple_history_ids() {
        assert!(matches!(
            Args::try_parse_from(["notifyctl", "clear", "7", "8"])
                .unwrap()
                .command,
            Command::Clear { ids } if ids == vec![7, 8]
        ));
    }
}
