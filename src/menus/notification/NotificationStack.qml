import QtQuick
import QtQuick.Controls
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
        height: Math.max(heading.height, clearGroup.height)

        NotificationButton {
            id: heading
            panel: root.panel
            scrollArea: root.scrollArea
            focusColor: root.panel.menuAccentColor
            focusBorderVisible: false
            width: Math.max(0, parent.width - clearGroup.width - root.panel.em * 0.35)
            horizontalPadding: 0
            Accessible.name: (root.expanded ? "Collapse " : "Expand ") + root.group.name + ", " + root.group.items.length + " notifications, " + root.group.newCount + " new"
            onClicked: root.toggled()

            contentItem: Item {
                Rectangle {
                    anchors.left: parent.left
                    anchors.leftMargin: root.panel.em * 1.1
                    anchors.right: parent.right
                    anchors.rightMargin: root.panel.em * 0.25
                    anchors.top: parent.top
                    anchors.bottom: parent.bottom
                    radius: Config.rounding * 0.6
                    color: "transparent"
                    border.width: heading.visualFocus ? 2 : 0
                    border.color: heading.focusColor
                    z: 1
                }

                Text {
                    id: arrow
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.expanded ? "⌄" : "›"
                    font.pixelSize: root.panel.em * 1.2
                    color: root.panel.menuAltColor
                    z: 2
                }

                Rectangle {
                    id: icon
                    x: root.panel.em * 1.3
                    height: parent.height
                    width: height
                    radius: height / 4
                    color: root.panel.menuAccentSurfaceColor
                    z: 2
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
                    anchors.right: newCount.left
                    anchors.margins: root.panel.em * 0.6
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.group.name
                    textFormat: Text.PlainText
                    font.family: Config.fontFamily
                    font.pixelSize: root.panel.em
                    font.bold: true
                    elide: Text.ElideRight
                    color: heading.activeFocus ? root.panel.menuAccentColor : root.panel.menuTextColor
                    z: 2
                }

                Text {
                    id: newCount
                    anchors.right: count.left
                    anchors.rightMargin: root.group.newCount > 0 ? root.panel.em * 0.45 : 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.group.newCount > 0 ? root.group.newCount + " new" : ""
                    font.family: Config.fontFamily
                    font.pixelSize: root.panel.small
                    color: root.panel.menuAccentColor
                    z: 2
                }

                Text {
                    id: count
                    anchors.right: parent.right
                    anchors.rightMargin: root.panel.em * 0.7
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.group.items.length
                    font.family: Config.fontFamily
                    font.pixelSize: root.panel.small
                    color: root.panel.menuAltColor
                    z: 2
                }
            }
        }

        NotificationButton {
            id: clearGroup
            panel: root.panel
            scrollArea: root.scrollArea
            anchors.right: parent.right
            width: Math.max(28, root.panel.em * 2)
            height: width
            text: ""
            Accessible.name: "Clear group: " + root.group.name
            onClicked: root.panel.requestClear(root.group)
            ToolTip.visible: hovered
            ToolTip.text: "Clear " + root.group.name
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
