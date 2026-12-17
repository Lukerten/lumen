import QtQuick
import "../../core"

Item {
    id: root

    required property var palette
    required property date now
    required property string nextStart
    readonly property real em: Config.fontSizeMedium
    implicitHeight: root.em * 2

    Text {
        id: title
        anchors.verticalCenter: parent.verticalCenter
        text: "Today"
        color: root.palette.menuTextColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeLarge
        font.weight: Font.DemiBold
    }

    Text {
        anchors.left: title.right
        anchors.leftMargin: root.em * 0.75
        anchors.baseline: title.baseline
        anchors.right: countdown.left
        anchors.rightMargin: root.em * 0.5
        text: Qt.formatDate(root.now, "ddd, d MMM")
        color: root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.8
        elide: Text.ElideRight
    }

    Text {
        id: countdown
        anchors.right: closeButton.left
        anchors.rightMargin: root.em * 0.6
        anchors.baseline: title.baseline
        text: {
            if (!root.nextStart)
                return "";
            const minutes = Math.ceil((new Date(root.nextStart) - root.now) / 60000);
            const hours = Math.floor(minutes / 60);
            const rest = minutes % 60;
            if (!hours)
                return "Next in " + rest + "m";
            return "Next in " + hours + "h" + (rest ? " " + rest + "m" : "");
        }
        color: root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: root.em * 0.8
    }

    Rectangle {
        id: closeButton
        anchors.top: parent.top
        anchors.right: parent.right
        width: root.em * 2
        height: width
        radius: Config.barRounding * 0.5
        color: closeMouse.containsMouse ? root.palette.menuAltSurfaceColor : "transparent"

        Text {
            anchors.centerIn: parent
            text: "×"
            color: root.palette.menuAltColor
            font.family: Config.fontFamily
            font.pixelSize: Config.fontSizeLarge
        }

        MouseArea {
            id: closeMouse
            anchors.fill: parent
            hoverEnabled: true
            cursorShape: Qt.PointingHandCursor
            onClicked: root.palette.close()
        }
    }
}
