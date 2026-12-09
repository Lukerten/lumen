import QtQuick
import Quickshell
import Quickshell.Services.Notifications
import Quickshell.Widgets
import "../core"

Item {
    id: root

    required property var notification

    readonly property bool urgent: notification.urgency === NotificationUrgency.Critical
    readonly property bool low: notification.urgency === NotificationUrgency.Low
    readonly property color accent: urgent ? Theme.notificationsColorUrgent : (low ? Theme.notificationsColorLow : Theme.notificationsColorNormal)
    readonly property string iconSource: {
        const icon = notification.appIcon;
        if (icon.length === 0)
            return "";
        if (icon.startsWith("/") || icon.startsWith("file:") || icon.startsWith("image:") || icon.startsWith("qrc:"))
            return icon;
        return Quickshell.iconPath(icon, true);
    }
    readonly property int timeoutMs: {
        // Quickshell 0.3.2 passes D-Bus expire_timeout through unchanged;
        // despite the QML docs wording, this value is already milliseconds.
        const senderTimeout = Number(notification.expireTimeout);
        if (senderTimeout === 0)
            return 0;
        if (senderTimeout > 0)
            return Math.ceil(senderTimeout);
        return urgent ? 0 : Config.notificationsTimeout;
    }

    property real entranceOpacity: 0

    implicitWidth: Config.notificationsWidth
    implicitHeight: content.implicitHeight + 2 * Config.notificationsPadding
    opacity: entranceOpacity

    Component.onCompleted: {
        entranceOpacity = 1;
        resetExpiry();
    }

    Behavior on opacity {
        NumberAnimation {
            duration: Motion.duration
            easing.type: Motion.easing
        }
    }

    function resetExpiry() {
        expiryTimer.stop();
        if (root.timeoutMs > 0) {
            expiryTimer.interval = root.timeoutMs;
            expiryTimer.start();
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Config.notificationsRounding
        color: Theme.notificationsBackground
        border.color: Theme.palette.base02
        clip: true

        Rectangle {
            width: 14
            anchors.top: parent.top
            anchors.bottom: parent.bottom
            color: root.accent
            radius: 4

            Rectangle {
                x: parent.width - width
                width: 4
                height: parent.height
                color: parent.color
            }
        }
    }

    Timer {
        id: expiryTimer

        onTriggered: root.notification.expire()
    }

    Connections {
        target: root.notification

        function onExpireTimeoutChanged() {
            root.resetExpiry();
        }
        function onUrgencyChanged() {
            root.resetExpiry();
        }
        function onAppNameChanged() {
            root.resetExpiry();
        }
        function onSummaryChanged() {
            root.resetExpiry();
        }
        function onBodyChanged() {
            root.resetExpiry();
        }
        function onActionsChanged() {
            root.resetExpiry();
        }
    }

    Column {
        id: content

        x: Config.notificationsPadding + 12
        y: Config.notificationsPadding
        width: root.width - x - 8
        spacing: 8

        Row {
            width: parent.width
            height: 32
            spacing: 10

            Rectangle {
                width: 30
                height: 30
                radius: Config.notificationsRounding
                color: Qt.darker(root.accent, 2.4)
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.centerIn: parent
                    visible: !appIcon.visible
                    text: root.notification.appName.length > 0 ? root.notification.appName.charAt(0).toUpperCase() : "•"
                    color: root.accent
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                    font.weight: Font.Bold
                }

                IconImage {
                    id: appIcon
                    anchors.fill: parent
                    anchors.margins: 5
                    source: root.iconSource
                    mipmap: true
                    asynchronous: true
                    visible: status === Image.Ready
                }
            }

            Column {
                anchors.verticalCenter: parent.verticalCenter
                width: parent.width - 30 - 10 - closeButton.width - 8
                spacing: 2

                Text {
                    width: parent.width
                    text: root.notification.appName.length > 0 ? root.notification.appName : "Notification"
                    color: Theme.notificationsColor
                    font.family: Config.fontFamily
                    font.pixelSize: Math.max(12, Config.fontSizeSmall)
                    elide: Text.ElideRight
                }

                Text {
                    width: parent.width
                    text: root.urgent ? "Urgent" : (root.low ? "Low" : "Normal")
                    color: Qt.darker(root.accent, 1.15)
                    font.family: Config.fontFamily
                    font.pixelSize: Math.max(12, Config.fontSizeSmall)
                    elide: Text.ElideRight
                }
            }

            Rectangle {
                id: closeButton

                width: 28
                height: 28
                radius: Config.notificationsRounding
                color: closeMouse.containsMouse ? Qt.darker(Theme.notificationsBackground, 1.2) : "transparent"
                anchors.verticalCenter: parent.verticalCenter

                Text {
                    anchors.centerIn: parent
                    text: "×"
                    color: Theme.notificationsColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                }

                MouseArea {
                    id: closeMouse
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.notification.dismiss()
                }
            }
        }

        Text {
            visible: root.notification.summary.length > 0
            width: parent.width
            text: root.notification.summary
            color: Theme.notificationsColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium
            font.weight: Font.DemiBold
            wrapMode: Text.WordWrap
            maximumLineCount: 2
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }

        Text {
            visible: root.notification.body.length > 0
            width: parent.width
            text: root.notification.body
            color: Theme.notificationsColor
            opacity: 0.88
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium
            wrapMode: Text.WordWrap
            maximumLineCount: 4
            elide: Text.ElideRight
            textFormat: Text.PlainText
        }

        Flow {
            id: actionRow

            visible: root.notification.actions.length > 0
            width: parent.width
            spacing: 6

            Repeater {
                model: root.notification.actions

                delegate: Rectangle {
                    required property var modelData

                    width: (actionRow.width - actionRow.spacing * (root.notification.actions.length - 1)) / root.notification.actions.length
                    height: 30
                    radius: Config.notificationsRounding
                    color: actionMouse.containsMouse ? Qt.darker(root.accent, 2.1) : Qt.darker(root.accent, 2.5)

                    Text {
                        id: actionLabel
                        anchors.centerIn: parent
                        width: parent.width - 24
                        text: modelData.identifier === "default" && modelData.text.trim().length === 0 ? "Open" : modelData.text
                        color: Theme.notificationsColor
                        font.family: Config.fontFamily
                        font.pixelSize: Math.max(12, Config.fontSizeSmall)
                        elide: Text.ElideRight
                    }

                    MouseArea {
                        id: actionMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: modelData.invoke()
                    }

                    Connections {
                        target: modelData

                        function onTextChanged() {
                            root.resetExpiry();
                        }
                    }
                }
            }
        }
    }
}
