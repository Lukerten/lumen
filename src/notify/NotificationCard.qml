import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import Quickshell.Widgets
import "../core"

Item {
    id: root

    required property var notification
    required property var runtime
    required property bool popupVisible

    readonly property bool urgent: notification.urgency === "critical"
    readonly property bool low: notification.urgency === "low"
    readonly property color accent: urgent ? Theme.notificationsColorUrgent : (low ? Theme.notificationsColorLow : Theme.notificationsColorNormal)
    readonly property int urgencyMarkSize: urgent ? 18 : (low ? 12 : 8)
    readonly property bool hasDefaultAction: notification.actions.some(action => action.key === "default")
    readonly property string imageKey: notification.hasImage ? `${notification.id}:${notification.generation}` : ""
    property string imageData: ""
    readonly property string iconSource: {
        const icon = notification.appIcon || "dialog-information";
        if (icon.startsWith("/") || icon.startsWith("file:") || icon.startsWith("image:") || icon.startsWith("qrc:"))
            return icon;
        return Quickshell.iconPath(icon, true);
    }
    readonly property string imageSource: {
        if (imageData)
            return imageData;
        const hints = notification.hints ?? {};
        const path = hints["image-path"] ?? hints.image_path ?? "";
        if (path === "" || path.startsWith("/") || path.startsWith("file:") || path.startsWith("image:") || path.startsWith("qrc:") || path.startsWith("data:"))
            return path;
        return Quickshell.iconPath(path, true);
    }

    implicitWidth: Config.notificationsWidth
    implicitHeight: card.implicitHeight

    // The popup model can move or remove delegates while applying a snapshot.
    Component.onCompleted: {
        Qt.callLater(acknowledgeIfReady);
        Qt.callLater(loadImage);
    }
    onNotificationChanged: Qt.callLater(acknowledgeIfReady)
    onVisibleChanged: Qt.callLater(acknowledgeIfReady)
    onPopupVisibleChanged: Qt.callLater(acknowledgeIfReady)
    onImageKeyChanged: {
        imageData = "";
        Qt.callLater(loadImage);
    }

    function acknowledgeIfReady() {
        if (root.popupVisible && root.visible && root.notification.lifecycle === "ready")
            root.runtime.present(root.notification.id);
    }

    function loadImage() {
        if (imageKey === "" || imageReader.running || imageReader.requestKey === imageKey)
            return;
        imageReader.requestKey = imageKey;
        imageReader.exec(["notifyctl", "image", String(notification.id), String(notification.generation)]);
    }

    Process {
        id: imageReader

        property string requestKey: ""

        stdout: StdioCollector {
            id: imageOutput
        }
        onExited: (code, processStatus) => {
            if (requestKey === root.imageKey && code === 0 && processStatus === 0)
                root.imageData = imageOutput.text.trim();
            else if (requestKey !== root.imageKey)
                Qt.callLater(root.loadImage);
        }
    }

    Rectangle {
        id: card

        width: parent.width
        implicitHeight: content.implicitHeight + 2 * Config.notificationsPadding
        radius: Config.notificationsRounding
        color: Theme.notificationsBackground
        border.color: Theme.palette.base02
        clip: true

        MouseArea {
            anchors.fill: parent
            enabled: root.hasDefaultAction
            acceptedButtons: Qt.LeftButton
            onClicked: root.runtime.invokeAction(root.notification, "default")
        }

        Column {
            id: content

            x: Config.notificationsPadding
            y: Config.notificationsPadding
            width: parent.width - x - Config.notificationsPadding
            spacing: 6

            Row {
                id: header

                width: parent.width
                spacing: 10
                height: 36

                Rectangle {
                    width: 34
                    height: 34
                    radius: Config.notificationsRounding
                    color: Theme.palette.base02
                    anchors.verticalCenter: parent.verticalCenter

                    Text {
                        anchors.centerIn: parent
                        visible: !appIcon.visible
                        text: root.notification.appName.length > 0 ? root.notification.appName.charAt(0).toUpperCase() : "•"
                        color: Theme.notificationsColor
                        font.family: Config.fontFamily
                        font.pixelSize: Math.max(12, Config.fontSizeSmall)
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

                Row {
                    id: headerText

                    anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 34 - closeButton.width - 2 * header.spacing
                    spacing: 7

                    Text {
                        width: parent.width - urgencyMark.width - headerText.spacing
                        text: root.notification.appName || "Notification"
                        color: Theme.notificationsColor
                        font.family: Config.fontFamily
                        font.pixelSize: Math.max(12, Config.fontSizeSmall)
                        elide: Text.ElideRight
                        verticalAlignment: Text.AlignVCenter
                    }

                    Item {
                        id: urgencyMark

                        width: root.urgencyMarkSize
                        height: root.urgencyMarkSize
                        anchors.verticalCenter: parent.verticalCenter
                        Accessible.name: root.urgent ? "Urgent notification" : (root.low ? "Low-priority notification" : "Normal-priority notification")

                        Rectangle {
                            anchors.fill: parent
                            radius: width / 2
                            color: root.low ? "transparent" : root.accent
                            border.width: root.low ? 2 : 0
                            border.color: root.accent

                            Text {
                                anchors.centerIn: parent
                                visible: root.urgent
                                text: "!"
                                color: Theme.notificationsBackground
                                font.family: Config.fontFamily
                                font.pixelSize: 13
                                font.weight: Font.Bold
                            }
                        }
                    }
                }

                Button {
                    id: closeButton

                    text: "×"
                    Accessible.name: `Dismiss ${root.notification.summary || "notification"}`
                    width: 28
                    height: 28
                    padding: 0
                    anchors.verticalCenter: parent.verticalCenter
                    onClicked: root.runtime.dismiss(root.notification.id)

                    contentItem: Text {
                        text: closeButton.text
                        color: Theme.notificationsColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeLarge
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }

                    background: Rectangle {
                        radius: Config.notificationsRounding
                        color: closeButton.hovered ? Qt.darker(Theme.notificationsBackground, 1.2) : "transparent"
                        border.width: closeButton.activeFocus ? 2 : 0
                        border.color: root.accent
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

            Rectangle {
                visible: root.imageSource !== "" && notificationImage.status !== Image.Error
                width: parent.width
                height: visible ? 160 : 0
                radius: Config.notificationsRounding
                color: Theme.palette.base01
                border.color: Theme.palette.base02
                clip: true

                Image {
                    id: notificationImage

                    anchors.fill: parent
                    anchors.margins: 1
                    source: root.imageSource
                    sourceSize.width: 360
                    sourceSize.height: 158
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                }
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
                maximumLineCount: 5
                elide: Text.ElideRight
                textFormat: Text.RichText
            }

            Flow {
                id: actionRow

                visible: root.notification.actions.length > 0
                width: parent.width
                spacing: 6

                Repeater {
                    model: root.notification.actions

                    delegate: Button {
                        required property var modelData

                        readonly property string actionLabel: modelData.key === "default" && modelData.label.trim() === "" ? "Open" : modelData.label
                        readonly property int actionCount: root.notification.actions.length
                        width: Math.max(72, Math.min(160, (actionRow.width - actionRow.spacing * (actionCount - 1)) / actionCount))
                        height: 34
                        text: actionLabel
                        Accessible.name: actionLabel
                        padding: 6
                        onClicked: root.runtime.invokeAction(root.notification, modelData.key)

                        contentItem: Text {
                            text: parent.text
                            color: Theme.notificationsColor
                            font.family: Config.fontFamily
                            font.pixelSize: Math.max(12, Config.fontSizeSmall)
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                        }

                        background: Rectangle {
                            radius: Config.notificationsRounding
                            color: parent.hovered ? Theme.palette.base02 : Theme.palette.base01
                            border.width: parent.activeFocus ? 2 : 1
                            border.color: parent.activeFocus ? root.accent : Theme.palette.base02
                        }
                    }
                }
            }
        }
    }
}
