import QtQuick
import "../../core"
import ".."

Column {
    id: root

    required property var panel
    required property var group
    required property var scrollArea
    required property bool expanded
    readonly property alias clearButton: clearGroup
    signal toggled

    spacing: panel.em * 0.55

    Item {
        width: parent.width
        height: heading.height

        NotificationButton {
            id: heading
            panel: root.panel
            scrollArea: root.scrollArea
            width: parent.width - clearGroup.width
            horizontalPadding: 0
            Accessible.name: (root.expanded ? "Collapse " : "Expand ") + root.group.name
            onClicked: root.toggled()

            contentItem: Item {
                Text {
                    id: arrow
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.expanded ? "⌄" : "›"
                    font.pixelSize: root.panel.em * 1.2
                    color: root.panel.menuAltColor
                }

                Rectangle {
                    id: icon
                    x: root.panel.em * 1.3
                    height: parent.height
                    width: height
                    radius: height / 4
                    color: Qt.alpha(root.panel.menuAccentColor, 0.15)
                    Text {
                        anchors.centerIn: parent
                        text: Array.from(root.group.name)[0].toUpperCase()
                        color: root.panel.menuAccentColor
                        font.family: Config.fontFamily
                        font.pixelSize: root.panel.em
                        font.bold: true
                    }
                }

                Text {
                    anchors.left: icon.right
                    anchors.right: count.left
                    anchors.margins: root.panel.em * 0.6
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.group.name
                    textFormat: Text.PlainText
                    font.family: Config.fontFamily
                    font.pixelSize: root.panel.em
                    font.bold: true
                    elide: Text.ElideRight
                    color: root.panel.menuTextColor
                }

                Text {
                    id: count
                    anchors.right: parent.right
                    anchors.rightMargin: root.panel.em * 0.5
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.group.items.length
                    font.family: Config.fontFamily
                    font.pixelSize: root.panel.small
                    color: root.panel.menuAltColor
                }
            }
        }

        NotificationButton {
            id: clearGroup
            panel: root.panel
            scrollArea: root.scrollArea
            anchors.right: parent.right
            text: "Clear group"
            Accessible.name: "Clear group: " + root.group.name
            onClicked: root.panel.requestClear(root.group)
        }
    }

    Repeater {
        model: root.expanded ? root.group.items : []
        delegate: NotificationEntry {
            required property var modelData
            panel: root.panel
            scrollArea: root.scrollArea
            entry: modelData
            x: root.panel.em * 1.3
            width: Math.max(0, root.width - x)
        }
    }
}
