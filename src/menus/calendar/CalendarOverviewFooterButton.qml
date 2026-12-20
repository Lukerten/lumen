import QtQuick
import "../../core"

Rectangle {
    id: root

    required property string label
    required property color labelColor
    required property int labelSize
    property real horizontalPadding: Config.fontSizeMedium

    signal clicked

    width: labelText.implicitWidth + root.horizontalPadding
    color: "transparent"

    Text {
        id: labelText
        anchors.centerIn: parent
        text: root.label
        color: root.labelColor
        font.family: Config.fontFamily
        font.pixelSize: root.labelSize
        font.weight: Font.DemiBold
    }

    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.PointingHandCursor
        onClicked: root.clicked()
    }
}
