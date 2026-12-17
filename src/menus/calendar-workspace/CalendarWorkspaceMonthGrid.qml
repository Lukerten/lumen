import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium
    readonly property var weekdays: ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]

    Column {
        anchors.fill: parent
        anchors.margins: root.em * 1.25
        spacing: root.em * 0.7

        Row {
            width: parent.width
            height: root.em * 3.2
            spacing: root.em * 0.5

            WorkspaceMonthButton {
                id: previousMonth
                direction: -1
                palette: root.palette
                workspace: root.workspace
            }
            WorkspaceMonthButton {
                id: nextMonth
                direction: 1
                palette: root.palette
                workspace: root.workspace
            }
            Text {
                id: monthTitle
                width: Math.max(0, parent.width - previousMonth.width - nextMonth.width - monthMode.width - weekMode.width - parent.spacing * 5)
                height: parent.height
                text: root.workspace.viewMode === "month" ? root.workspace.monthNames[root.workspace.currentMonth.getMonth()] + " " + root.workspace.currentMonth.getFullYear() : Qt.formatDate(root.workspace.firstGridDate, "d MMM") + " – " + Qt.formatDate(new Date(root.workspace.firstGridDate.getFullYear(), root.workspace.firstGridDate.getMonth(), root.workspace.firstGridDate.getDate() + 6), "d MMM yyyy")
                color: root.palette.menuTextColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeLarge
                font.weight: Font.DemiBold
                verticalAlignment: Text.AlignVCenter
                elide: Text.ElideRight
                maximumLineCount: 1
            }
            WorkspaceViewButton {
                id: monthMode
                mode: "month"
                palette: root.palette
                workspace: root.workspace
            }
            WorkspaceViewButton {
                id: weekMode
                mode: "week"
                palette: root.palette
                workspace: root.workspace
            }
        }

        Row {
            visible: root.workspace.viewMode === "month"
            width: parent.width
            height: root.em * 2.2
            Repeater {
                model: root.weekdays
                delegate: Text {
                    required property string modelData
                    width: parent.width / 7
                    height: parent.height
                    text: modelData
                    color: root.palette.menuAltColor
                    font.family: Config.fontFamily
                    font.pixelSize: root.em * 0.75
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.6
                    leftPadding: Math.round(root.em * 0.36)
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        Item {
            id: monthGrid
            visible: root.workspace.viewMode === "month"
            clip: true
            width: parent.width
            height: parent.height - root.em * 7.3
            Grid {
                anchors.fill: parent
                columns: 7
                rows: root.workspace.calendarRows
                Repeater {
                    model: root.workspace.calendarCellCount
                    delegate: CalendarWorkspaceDayCell {
                        required property int index
                        width: monthGrid.width / 7
                        height: monthGrid.height / root.workspace.calendarRows
                        palette: root.palette
                        workspace: root.workspace
                        cellIndex: index
                    }
                }
            }

            Repeater {
                model: root.workspace.calendarRows
                delegate: Rectangle {
                    required property int index
                    y: Math.round(index * monthGrid.height / root.workspace.calendarRows)
                    width: monthGrid.width
                    height: 1
                    color: Qt.alpha(root.palette.menuAltColor, 0.16)
                }
            }
        }

        CalendarWorkspaceWeekGrid {
            visible: root.workspace.viewMode === "week"
            width: parent.width
            height: parent.height - root.em * 3.9
            palette: root.palette
            workspace: root.workspace
        }
    }
}
