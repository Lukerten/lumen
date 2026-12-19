use clap::{Parser, Subcommand, ValueEnum};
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
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ZenCommand {
    Status,
    Enable,
    Disable,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let mode = match args.command {
        Command::Zen { mode } => mode,
    };

    let connection = Connection::session().await?;
    let proxy = Proxy::new(&connection, SERVICE, OBJECT_PATH, CONTROL_INTERFACE).await?;

    match mode {
        ZenCommand::Status => {
            let enabled: bool = proxy.call("GetZen", &()).await?;
            println!(
                "Zen mode is {}",
                if enabled { "enabled" } else { "disabled" }
            );
        }
        ZenCommand::Enable => {
            let _: () = proxy.call("SetZen", &(true,)).await?;
            println!("Zen mode enabled");
        }
        ZenCommand::Disable => {
            let _: () = proxy.call("SetZen", &(false,)).await?;
            println!("Zen mode disabled");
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
}
