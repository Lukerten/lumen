import QtQuick
import "../../core"
import "../../notify"
import ".."

Rectangle {
    id: root

    required property var panel
    required property var entry
    required property var scrollArea
    readonly property bool low: entry.urgency === "low"
    readonly property bool critical: entry.urgency === "critical"
    readonly property real pad: panel.em * (low ? 0.55 : 0.8)
    readonly property color restingColor: low ? Qt.tint(panel.menuSurfaceColor, Qt.alpha(panel.menuAccentSurfaceColor, 0.5)) : panel.menuAccentSurfaceColor
    readonly property bool actionFocused: {
        let focusedItem = Window.window?.activeFocusItem;
        while (focusedItem) {
            if (focusedItem === root)
                return true;
            focusedItem = focusedItem.parent;
        }
        return false;
    }

    implicitHeight: copy.implicitHeight + 2 * pad
    color: actionFocused ? Qt.tint(restingColor, Qt.alpha(panel.menuAccentColor, 0.18)) : restingColor
    border.width: actionFocused ? 2 : 1
    border.color: actionFocused ? panel.menuAccentColor : (critical ? Theme.notificationsColorUrgent : panel.menuAltSurfaceColor)
    radius: Config.rounding

    Rectangle {
        x: -root.panel.em * 0.65
        width: 1
        height: parent.height
        color: root.panel.menuAltSurfaceColor
    }

    Column {
        id: copy
        x: root.pad
        y: root.pad
        width: Math.max(0, parent.width - 2 * x)
        spacing: root.panel.em * 0.3

        Item {
            width: parent.width
            height: Math.max(title.implicitHeight, age.implicitHeight, close.implicitHeight)

            Text {
                id: title
                anchors.verticalCenter: parent.verticalCenter
                width: Math.max(0, age.x - root.panel.em * (held.visible ? 1.5 : 0.5))
                text: root.entry.summary || root.entry.appName
                textFormat: Text.PlainText
                font.family: Config.fontFamily
                font.pixelSize: root.low ? root.panel.small : root.panel.em
                font.bold: true
                elide: Text.ElideRight
                color: root.critical ? Theme.notificationsColorUrgent : root.panel.menuTextColor
            }

            Rectangle {
                id: held
                visible: root.entry.lifecycle === "held"
                anchors.right: age.left
                anchors.rightMargin: root.panel.em * 0.5
                anchors.verticalCenter: parent.verticalCenter
                width: root.panel.em * 0.5
                height: width
                radius: width / 2
                color: root.panel.menuAccentColor
                Accessible.name: "Held by Zen mode"
            }

            Text {
                id: age
                anchors.right: close.left
                anchors.verticalCenter: parent.verticalCenter
                text: root.panel.age(root.entry.receivedAtMs)
                font.family: Config.fontFamily
                font.pixelSize: root.panel.small
                color: root.panel.menuAltColor
            }

            NotificationButton {
                id: close
                panel: root.panel
                scrollArea: root.scrollArea
                anchors.right: parent.right
                anchors.rightMargin: -root.pad * 0.6
                anchors.verticalCenter: parent.verticalCenter
                text: "×"
                Accessible.name: "Clear " + title.text
                onClicked: {
                    if (activeFocus)
                        root.panel.focusList();
                    NotificationRuntime.clear(root.entry.id);
                }
            }
        }

        Text {
            visible: text.length > 0
            width: parent.width
            text: root.entry.body
            textFormat: Text.RichText
            font.family: Config.fontFamily
            font.pixelSize: root.low ? root.panel.small : root.panel.em
            wrapMode: Text.Wrap
            color: root.panel.menuAltColor
        }

        Flow {
            visible: root.entry.actions.length > 0
            width: parent.width
            spacing: 4
            Repeater {
                model: root.entry.actions
                delegate: NotificationButton {
                    required property var modelData
                    panel: root.panel
                    scrollArea: root.scrollArea
                    width: Math.min(implicitWidth, parent.width)
                    ink: root.panel.menuAccentColor
                    text: modelData.label.trim() || (modelData.key === "default" ? "Open" : modelData.key)
                    onClicked: NotificationRuntime.invokeAction(root.entry, modelData.key)
                }
            }
        }
    }
}
