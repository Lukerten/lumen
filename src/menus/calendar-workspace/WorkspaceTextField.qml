import QtQuick
import "../../core"

Column {
    id: root

    required property string label
    property alias text: input.text
    required property var palette
    readonly property real em: Config.fontSizeMedium
    spacing: root.em * 0.25

    Text {
        text: root.label
        color: root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium * 0.78
    }

    Rectangle {
        width: parent.width
        height: root.em * 2.5
        radius: Config.barRounding * 0.5
        color: root.palette.menuSurfaceColor
        border.color: input.activeFocus ? root.palette.menuAccentColor : root.palette.menuAltSurfaceColor
        TextInput {
            id: input
            anchors.fill: parent
            anchors.leftMargin: root.em * 0.6
            anchors.rightMargin: root.em * 0.6
            color: root.palette.menuTextColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeMedium * 0.78
            verticalAlignment: TextInput.AlignVCenter
            activeFocusOnTab: true
            selectByMouse: true
        }
    }
}
