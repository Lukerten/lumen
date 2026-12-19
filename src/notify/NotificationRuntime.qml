import QtQuick
import Quickshell
import Quickshell.Io
import "../core"

Item {
    id: root

    visible: false
    width: 0
    height: 0

    readonly property var notifications: notificationModel

    function run(command) {
        Quickshell.execDetached(command);
    }

    function present(id) {
        run(["notifyctl", "presented", String(id), "--default-timeout-ms", String(Config.notificationsTimeout)]);
    }

    function dismiss(id) {
        run(["notifyctl", "dismiss", String(id)]);
    }

    function invokeAction(id, key) {
        run(["notifyctl", "action", String(id), key]);
    }

    function applySnapshot(line) {
        let snapshot;
        try {
            snapshot = JSON.parse(line);
        } catch (error) {
            console.warn("lumen: invalid notification snapshot:", error);
            return;
        }

        if (snapshot.type !== "snapshot" || !Array.isArray(snapshot.notifications))
            return;

        for (let index = 0; index < snapshot.notifications.length; index++) {
            const notification = snapshot.notifications[index];
            let existing = -1;
            for (let row = 0; row < notificationModel.count; row++) {
                if (notificationModel.get(row).notificationId === notification.id) {
                    existing = row;
                    break;
                }
            }

            if (existing < 0) {
                notificationModel.insert(index, {
                    notificationId: notification.id,
                    snapshotJson: JSON.stringify(notification)
                });
            } else {
                if (existing !== index)
                    notificationModel.move(existing, index, 1);
                notificationModel.setProperty(index, "snapshotJson", JSON.stringify(notification));
            }
        }

        while (notificationModel.count > snapshot.notifications.length)
            notificationModel.remove(snapshot.notifications.length);
    }

    ListModel {
        id: notificationModel
    }

    Process {
        id: watcher

        command: ["notifyctl", "watch"]
        running: Config.serviceEnable("notify")

        stdout: SplitParser {
            onRead: line => root.applySnapshot(line)
        }

        stderr: SplitParser {
            onRead: line => console.warn("notifyctl:", line)
        }

        onExited: {
            notificationModel.clear();
            if (Config.serviceEnable("notify"))
                reconnect.start();
        }
    }

    Timer {
        id: reconnect

        interval: 1000
        onTriggered: watcher.running = true
    }
}
