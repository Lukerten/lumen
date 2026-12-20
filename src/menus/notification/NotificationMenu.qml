import QtQuick
import Quickshell
import "../../core"
import "../../notify"
import ".."

Menu {
    id: root

    menuName: "notification"
    defaultAlignment: "right"
    defaultHeight: "full"
    contentPadding: em * 1.35

    readonly property real em: Config.fontSizeMedium
    readonly property int small: Math.max(12, Math.round(em * 0.85))
    readonly property int count: NotificationRuntime.centerItems.length
    property var collapsed: []
    readonly property var stacks: {
        if (!opened && !closing)
            return [];
        const groups = new Map();
        const items = NotificationRuntime.centerItems.slice().sort((a, b) => b.receivedAtMs - a.receivedAtMs || b.id - a.id);
        for (const item of items) {
            const name = item.appName.trim() || item.hints["desktop-entry"] || "Unknown app";
            const key = item.hints["desktop-entry"] || name;
            if (!groups.has(key))
                groups.set(key, {
                    key,
                    name,
                    items: []
                });
            groups.get(key).items.push(item);
        }
        return Array.from(groups.values());
    }

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    function age(timestamp) {
        if (!timestamp)
            return "";
        const minutes = Math.floor((clock.date.getTime() - timestamp) / 60000);
        if (minutes < 1)
            return "now";
        if (minutes < 60)
            return minutes + " min";
        return minutes < 1440 ? Math.floor(minutes / 60) + " h" : Math.floor(minutes / 1440) + " d";
    }

    Item {
        anchors.fill: parent
        implicitWidth: root.em * 23
        implicitHeight: header.height + list.contentHeight + footer.height

        Item {
            id: header
            width: parent.width
            height: root.em * 3.2

            Text {
                id: title
                width: Math.min(implicitWidth, Math.max(0, clear.x - badge.width - root.em))
                text: "Notifications"
                font.family: Config.fontFamily
                font.pixelSize: root.em * 1.3
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: root.small
                font.bold: true
                color: root.menuTextColor
                elide: Text.ElideRight
            }

            Rectangle {
                id: badge
                x: title.width + root.em * 0.6
                anchors.verticalCenter: title.verticalCenter
                width: total.implicitWidth + root.em
                height: total.implicitHeight + 6
                radius: height / 2
                color: Qt.alpha(root.menuAccentColor, 0.14)
                Text {
                    id: total
                    anchors.centerIn: parent
                    text: root.count + " saved"
                    font.family: Config.fontFamily
                    font.pixelSize: root.small
                    font.bold: true
                    color: root.menuAccentColor
                }
            }

            NotificationButton {
                id: clear
                panel: root
                anchors.right: parent.right
                anchors.verticalCenter: title.verticalCenter
                text: "Clear all"
                enabled: root.count > 0
                onClicked: NotificationRuntime.clearItems(NotificationRuntime.centerItems)
            }

            Rectangle {
                anchors.bottom: parent.bottom
                width: parent.width
                height: 1
                color: root.menuAltSurfaceColor
            }
        }

        ScrollArea {
            id: list
            anchors.top: header.bottom
            anchors.bottom: footer.top
            width: parent.width

            Column {
                width: parent.width
                spacing: root.em
                topPadding: root.em
                bottomPadding: root.em

                Text {
                    visible: root.count === 0
                    width: parent.width
                    height: visible ? root.em * 4 : 0
                    text: NotificationRuntime.connected ? "No notifications" : "Connecting to notifyd…"
                    font.family: Config.fontFamily
                    font.pixelSize: root.em
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: root.menuAltColor
                }

                Repeater {
                    model: root.stacks
                    delegate: NotificationStack {
                        required property var modelData
                        width: parent.width
                        panel: root
                        group: modelData
                        expanded: !root.collapsed.includes(group.key)
                        onToggled: root.collapsed = expanded ? root.collapsed.concat(group.key) : root.collapsed.filter(key => key !== group.key)
                    }
                }
            }
        }

        Item {
            id: footer
            anchors.bottom: parent.bottom
            width: parent.width
            height: root.em * 2.8

            Rectangle {
                width: parent.width
                height: 1
                color: root.menuAltSurfaceColor
            }

            NotificationButton {
                id: zen
                panel: root
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                enabled: NotificationRuntime.connected
                ink: NotificationRuntime.zen ? root.menuAccentColor : root.menuAltColor
                text: "Zen mode: " + (NotificationRuntime.zen ? "On" : "Off")
                onClicked: NotificationRuntime.toggleZen()
            }
        }
    }
}
