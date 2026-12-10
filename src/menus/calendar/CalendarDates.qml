import QtQuick
import "../../core"

Item {
    id: root

    property date currentMonth: new Date()
    property date selectedDate: new Date()
    property date today: new Date()
    property color textColor: Theme.palette.base05
    property color accentColor: Theme.palette.base0D
    property color altColor: Theme.palette.base04
    property color backgroundColor: Theme.palette.base00
    property color backgroundAccentColor: Theme.palette.base01
    property color backgroundAltColor: Theme.palette.base02

    signal monthRequested(int amount)
    signal dateSelected(date date)
    signal todayRequested

    readonly property real em: Config.fontSizeMedium
    readonly property real cellSize: root.em * 3.2
    readonly property real weekNumberWidth: root.em * 3.2
    readonly property real calendarWidth: root.weekNumberWidth + root.cellSize * 7
    readonly property real gap: root.em * 0.75
    readonly property real headerHeight: root.em * 2.8
    readonly property real weekdayHeight: root.em * 2.4
    readonly property real gridHeight: root.cellSize * 6
    readonly property real bodyHeight: root.weekdayHeight + root.gridHeight

    readonly property var weekdays: ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"]
    readonly property var monthNames: ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
    readonly property int firstDayOffset: (root.currentMonth.getDay() + 6) % 7
    readonly property string monthTitle: root.monthNames[root.currentMonth.getMonth()] + " " + root.currentMonth.getFullYear()
    readonly property var calendarDays: {
        const days = [];
        const firstDate = new Date(root.currentMonth.getFullYear(), root.currentMonth.getMonth(), 1 - root.firstDayOffset);
        for (let cell = 0; cell < 42; cell++) {
            const date = new Date(firstDate.getFullYear(), firstDate.getMonth(), firstDate.getDate() + cell);
            days.push({
                date: date,
                day: date.getDate(),
                inMonth: date.getMonth() === root.currentMonth.getMonth()
            });
        }
        return days;
    }
    readonly property var calendarWeeks: {
        const weeks = [];
        for (let week = 0; week < 6; week++)
            weeks.push(root.weekNumberForDate(root.calendarDays[week * 7].date));
        return weeks;
    }

    implicitWidth: root.calendarWidth
    implicitHeight: root.headerHeight + root.gap + root.bodyHeight

    function weekNumberForDate(date) {
        const utcDate = new Date(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()));
        const dayNumber = utcDate.getUTCDay() || 7;
        utcDate.setUTCDate(utcDate.getUTCDate() + 4 - dayNumber);
        const yearStart = new Date(Date.UTC(utcDate.getUTCFullYear(), 0, 1));
        return Math.ceil(((utcDate - yearStart) / 86400000 + 1) / 7);
    }

    function dateKey(date) {
        return date.getFullYear() * 10000 + (date.getMonth() + 1) * 100 + date.getDate();
    }

    Column {
        anchors.fill: parent
        spacing: root.gap

        Rectangle {
            id: heading

            width: parent.width
            height: root.headerHeight
            radius: Config.barRounding
            color: root.backgroundAccentColor

            Row {
                anchors.fill: parent
                anchors.leftMargin: root.em * 0.5
                anchors.rightMargin: root.em * 0.5
                spacing: root.em * 0.4

                Rectangle {
                    id: previousButton
                    width: root.em * 2
                    height: width
                    anchors.verticalCenter: parent.verticalCenter
                    radius: width / 2
                    color: previousMouse.containsMouse ? root.backgroundAccentColor : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "‹"
                        color: root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeLarge
                    }

                    MouseArea {
                        id: previousMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.monthRequested(-1)
                    }
                }

                Text {
                    width: parent.width - previousButton.width - nextButton.width - todayButton.width - root.em * 1.2
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignHCenter
                    text: root.monthTitle
                    color: root.altColor
                    font.family: Config.fontFamily
                    font.pixelSize: Config.fontSizeMedium
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                }

                Rectangle {
                    id: nextButton
                    width: root.em * 2
                    height: width
                    anchors.verticalCenter: parent.verticalCenter
                    radius: width / 2
                    color: nextMouse.containsMouse ? root.backgroundAccentColor : "transparent"

                    Text {
                        anchors.centerIn: parent
                        text: "›"
                        color: root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeLarge
                    }

                    MouseArea {
                        id: nextMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.monthRequested(1)
                    }
                }

                Rectangle {
                    id: todayButton
                    width: todayLabel.implicitWidth + root.em
                    height: root.em * 2.2
                    anchors.verticalCenter: parent.verticalCenter
                    radius: height / 2
                    color: todayMouse.containsMouse ? root.backgroundAccentColor : "transparent"

                    Text {
                        id: todayLabel
                        anchors.centerIn: parent
                        text: "Today"
                        color: root.accentColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                        font.weight: Font.DemiBold
                    }

                    MouseArea {
                        id: todayMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.todayRequested()
                    }
                }
            }
        }

        Column {
            width: parent.width
            height: root.bodyHeight

            Row {
                width: parent.width
                height: root.weekdayHeight
                spacing: 0

                Item {
                    width: root.weekNumberWidth
                    height: parent.height

                    Text {
                        anchors.centerIn: parent
                        text: "KW"
                        color: root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                        font.weight: Font.DemiBold
                    }
                }

                Repeater {
                    model: root.weekdays

                    Text {
                        required property string modelData
                        required property int index
                        width: root.cellSize
                        height: root.weekdayHeight
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        text: modelData
                        color: index > 4 ? root.altColor : root.textColor
                        font.family: Config.fontFamily
                        font.pixelSize: Config.fontSizeMedium
                    }
                }
            }

            Row {
                width: parent.width
                height: root.gridHeight
                spacing: 0

                Column {
                    width: root.weekNumberWidth
                    height: parent.height

                    Repeater {
                        model: root.calendarWeeks

                        delegate: Item {
                            id: weekNumberCell
                            required property int modelData
                            required property int index

                            width: root.weekNumberWidth
                            height: root.cellSize

                            readonly property var firstDate: root.calendarDays[index * 7].date
                            readonly property var lastDate: root.calendarDays[index * 7 + 6].date
                            readonly property bool isCurrentWeek: root.dateKey(root.today) >= root.dateKey(firstDate) && root.dateKey(root.today) <= root.dateKey(lastDate)

                            Rectangle {
                                anchors.centerIn: parent
                                width: root.em * 2.4
                                height: root.em * 1.8
                                radius: height / 2
                                color: weekNumberCell.isCurrentWeek ? root.backgroundAccentColor : "transparent"
                            }

                            Text {
                                anchors.centerIn: parent
                                text: weekNumberCell.modelData
                                color: weekNumberCell.isCurrentWeek ? root.accentColor : root.textColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium
                                font.weight: weekNumberCell.isCurrentWeek ? Font.DemiBold : Font.Normal
                            }
                        }
                    }
                }

                Item {
                    width: root.cellSize * 7
                    height: root.gridHeight

                    Repeater {
                        model: root.calendarDays

                        delegate: Item {
                            id: dayCell
                            required property int index
                            required property var modelData

                            readonly property bool isToday: modelData.date.getFullYear() === root.today.getFullYear() && modelData.date.getMonth() === root.today.getMonth() && modelData.date.getDate() === root.today.getDate()
                            readonly property bool isSelected: modelData.date.getFullYear() === root.selectedDate.getFullYear() && modelData.date.getMonth() === root.selectedDate.getMonth() && modelData.date.getDate() === root.selectedDate.getDate()
                            property bool hovered: false

                            x: (index % 7) * root.cellSize
                            y: Math.floor(index / 7) * root.cellSize
                            width: root.cellSize
                            height: root.cellSize

                            Rectangle {
                                anchors.centerIn: parent
                                width: parent.width * 0.78
                                height: width
                                radius: width / 2
                                color: dayCell.isSelected ? root.accentColor : dayCell.hovered ? root.backgroundAltColor : "transparent"
                                border.width: dayCell.isToday && !dayCell.isSelected ? Math.max(1, root.em / 14) : 0
                                border.color: root.accentColor
                            }

                            Text {
                                anchors.fill: parent
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                                text: dayCell.modelData.day
                                color: dayCell.isSelected ? root.backgroundColor : !dayCell.modelData.inMonth ? root.altColor : root.textColor
                                font.family: Config.fontFamily
                                font.pixelSize: Config.fontSizeMedium
                            }

                            MouseArea {
                                anchors.fill: parent
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                onEntered: dayCell.hovered = true
                                onExited: dayCell.hovered = false
                                onClicked: {
                                    root.dateSelected(dayCell.modelData.date);
                                    if (!dayCell.modelData.inMonth)
                                        root.monthRequested(dayCell.modelData.date.getMonth() - root.currentMonth.getMonth() + 12 * (dayCell.modelData.date.getFullYear() - root.currentMonth.getFullYear()));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
