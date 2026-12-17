import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var palette
    required property var workspace
    required property int cellIndex
    readonly property real em: Config.fontSizeMedium
    readonly property date date: new Date(workspace.firstGridDate.getFullYear(), workspace.firstGridDate.getMonth(), workspace.firstGridDate.getDate() + cellIndex, 12)
    readonly property string dateKey: Qt.formatDate(root.date, "yyyy-MM-dd")
    readonly property var dayEvents: workspace.eventsForDate(root.dateKey)
    readonly property bool inMonth: root.date.getMonth() === workspace.currentMonth.getMonth()
    readonly property bool selected: root.dateKey === workspace.selectedKey
    readonly property bool today: root.dateKey === Qt.formatDate(new Date(), "yyyy-MM-dd")

    readonly property real inset: Math.round(root.em * 0.36)
    clip: true

    Rectangle {
        anchors.fill: parent
        anchors.margins: 1
        radius: Config.barRounding * 0.45
        color: root.selected ? Qt.alpha(root.palette.menuAccentColor, 0.12) : hit.containsMouse ? Qt.alpha(root.palette.menuAltSurfaceColor, 0.34) : "transparent"
        border.width: root.selected ? 1 : 0
        border.color: Qt.alpha(root.palette.menuAccentColor, 0.52)
    }

    MouseArea {
        id: hit
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        onClicked: root.workspace.selectDate(root.date)
    }

    Column {
        anchors.fill: parent
        anchors.leftMargin: root.inset
        anchors.rightMargin: root.inset
        anchors.topMargin: root.em * 0.42
        spacing: root.em * 0.12

        Item {
            width: parent.width
            height: root.em * 1.65
            Rectangle {
                anchors.left: number.left
                anchors.leftMargin: -root.em * 0.25
                anchors.verticalCenter: number.verticalCenter
                width: number.implicitWidth + root.em * 0.5
                height: root.em * 1.45
                radius: Config.barRounding * 0.45
                color: root.palette.menuAccentColor
                visible: root.today
            }
            Text {
                id: number
                text: root.date.getDate()
                color: root.today ? Theme.palette.base00 : root.inMonth || root.selected ? root.palette.menuTextColor : Qt.alpha(root.palette.menuAltColor, 0.65)
                font.family: Config.fontFamily
                font.pixelSize: root.em
                font.weight: root.today || root.selected ? Font.Bold : Font.DemiBold
            }
            Text {
                visible: root.dayEvents.length > 2
                anchors.right: parent.right
                anchors.verticalCenter: number.verticalCenter
                text: "+" + (root.dayEvents.length - 2)
                color: root.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: root.em * 0.75
            }
        }

        Repeater {
            model: root.dayEvents.slice(0, 2)
            delegate: MouseArea {
                id: eventRow
                required property var modelData
                width: parent.width
                height: root.em * 1.25
                opacity: root.inMonth ? 1 : 0.65
                clip: true
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.workspace.selectEvent(modelData)

                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.max(3, Math.round(root.em * 0.34))
                    height: width
                    radius: width / 2
                    color: Theme.palette[root.workspace.colorFor(eventRow.modelData)] ?? root.palette.menuAccentColor
                }

                Text {
                    anchors.fill: parent
                    anchors.leftMargin: Math.round(root.em * 0.65)
                    text: eventRow.modelData.title
                    textFormat: Text.PlainText
                    color: root.palette.menuTextColor
                    font.family: Config.fontFamily
                    font.pixelSize: root.em * 0.75
                    font.underline: eventRow.containsMouse
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }
    }
}
