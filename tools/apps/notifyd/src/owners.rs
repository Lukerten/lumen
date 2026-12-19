use crate::service::Notifications;
use futures_util::StreamExt;
use zbus::{Connection, MatchRule, MessageStream, fdo::NameOwnerChanged, message::Type};

pub async fn subscribe_to_owner_changes(connection: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")?
        .interface("org.freedesktop.DBus")?
        .member("NameOwnerChanged")?
        .build();
    MessageStream::for_match_rule(rule, connection, Some(32)).await
}

pub async fn remove_disconnected_senders(
    connection: Connection,
    service: Notifications,
    mut stream: MessageStream,
) {
    while let Some(Ok(message)) = stream.next().await {
        let Some(signal) = NameOwnerChanged::from_message(message) else {
            continue;
        };
        let Ok(args) = signal.args() else { continue };
        if args.new_owner().is_none() {
            if service
                .close_sender(&connection, args.name().as_str())
                .await
                .is_err()
            {
                return;
            }
        }
    }
}
