import QtQuick
import QtQuick.Controls
import "../../core"

AbstractButton {
    id: root

    required property var panel
    property color ink: panel.menuAltColor
    property var scrollArea: null

    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    horizontalPadding: panel.em * 0.45
    implicitWidth: Math.max(28, implicitContentWidth + horizontalPadding * 2)
    implicitHeight: Math.max(28, panel.em * 2)
    opacity: enabled ? 1 : 0.5

    onActiveFocusChanged: if (activeFocus)
        scrollArea?.reveal(root)

    background: Rectangle {
        radius: Config.rounding * 0.6
        color: root.hovered || root.down ? root.panel.menuAltSurfaceColor : "transparent"
        border.width: root.visualFocus ? 2 : 0
        border.color: root.panel.menuTextColor
    }

    contentItem: Text {
        text: root.text
        textFormat: Text.PlainText
        font.family: Config.fontFamily
        font.pixelSize: root.panel.small
        color: root.hovered ? root.panel.menuTextColor : root.ink
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
}
