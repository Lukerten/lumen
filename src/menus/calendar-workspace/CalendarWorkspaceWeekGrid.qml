import QtQuick
import "../../core"
import ".."

Item {
    id: weekGrid
    clip: true

    required property var palette
    required property var workspace
    readonly property real em: Config.fontSizeMedium

    readonly property real leftInset: weekGrid.em * 0.7
    readonly property real rightInset: weekGrid.em * 0.35
    readonly property real gutter: weekGrid.em * 3.5
    readonly property real hourHeight: weekGrid.em * 1.8
    readonly property int firstHour: 6
    readonly property int lastHour: 24
    readonly property int hourCount: weekGrid.lastHour - weekGrid.firstHour
    readonly property real contentWidth: Math.max(0, weekGrid.width - weekGrid.leftInset - weekGrid.rightInset)
    readonly property real dayWidth: Math.max(0, (weekGrid.contentWidth - weekGrid.gutter) / 7)
    readonly property real timelineHeight: hourHeight * hourCount
    readonly property var allDaySlots: weekGrid.getAllDaySlots()
    readonly property int allDayLaneCount: Math.max(1, weekGrid.allDaySlots.reduce((count, slot) => Math.max(count, slot.lane + 1), 0))
    readonly property real allDayHeight: Math.max(weekGrid.em * 2.4, weekGrid.allDayLaneCount * weekGrid.em * 1.3 + weekGrid.em * 0.4)

    function dateForDay(index) {
        const first = weekGrid.workspace.firstGridDate;
        return new Date(first.getFullYear(), first.getMonth(), first.getDate() + index, 12);
    }

    function assignLanes(slots) {
        const laneEnds = [];
        let groupStart = 0;
        let groupEnd = 0;

        function finishGroup(endIndex) {
            for (let i = groupStart; i < endIndex; i++)
                slots[i].laneCount = laneEnds.length;
        }

        for (let i = 0; i < slots.length; i++) {
            if (i > groupStart && slots[i].start >= groupEnd) {
                finishGroup(i);
                groupStart = i;
                laneEnds.length = 0;
            }
            let lane = laneEnds.findIndex(end => end <= slots[i].start);
            if (lane < 0)
                lane = laneEnds.length;
            slots[i].lane = lane;
            laneEnds[lane] = slots[i].end;
            groupEnd = Math.max(groupEnd, slots[i].end);
        }
        finishGroup(slots.length);
        return slots;
    }

    function timedEventsFor(key) {
        const slots = weekGrid.workspace.eventsForDate(key).filter(event => !event.all_day).map(event => {
            const startDate = event.local_start.slice(0, 10);
            const endDate = event.local_end.slice(0, 10);
            const start = startDate < key ? weekGrid.firstHour * 60 : Number(event.local_start.slice(11, 13)) * 60 + Number(event.local_start.slice(14, 16));
            const end = endDate > key ? weekGrid.lastHour * 60 : Number(event.local_end.slice(11, 13)) * 60 + Number(event.local_end.slice(14, 16));
            return {
                event: event,
                start: Math.max(start, weekGrid.firstHour * 60),
                end: Math.min(end, weekGrid.lastHour * 60),
                lane: 0,
                laneCount: 1
            };
        }).filter(slot => slot.end > slot.start).sort((a, b) => a.start - b.start || b.end - a.end);
        return weekGrid.assignLanes(slots);
    }

    function dayNumber(key) {
        const parts = key.split("-").map(Number);
        return Math.floor(Date.UTC(parts[0], parts[1] - 1, parts[2]) / 86400000);
    }

    function getAllDaySlots() {
        const weekStart = Qt.formatDate(weekGrid.workspace.firstGridDate, "yyyy-MM-dd");
        const weekStartDay = weekGrid.dayNumber(weekStart);
        const weekEnd = Qt.formatDate(new Date(weekGrid.workspace.firstGridDate.getFullYear(), weekGrid.workspace.firstGridDate.getMonth(), weekGrid.workspace.firstGridDate.getDate() + 7), "yyyy-MM-dd");
        const slots = weekGrid.workspace.allDayEventsOverlappingRange(weekStart, weekEnd).map(event => ({
                    event: event,
                    start: Math.max(0, weekGrid.dayNumber(event.local_start.slice(0, 10)) - weekStartDay),
                    end: Math.min(7, weekGrid.dayNumber(event.local_end.slice(0, 10)) - weekStartDay),
                    lane: 0
                })).filter(slot => slot.end > slot.start).sort((a, b) => a.start - b.start || b.end - a.end);

        return weekGrid.assignLanes(slots);
    }

    Column {
        anchors.fill: parent
        anchors.leftMargin: weekGrid.leftInset
        anchors.rightMargin: weekGrid.rightInset
        spacing: weekGrid.em * 0.35

        Row {
            id: weekHeader
            width: parent.width
            height: weekGrid.em * 3
            Item {
                width: weekGrid.gutter
                height: parent.height
            }
            Repeater {
                model: 7
                delegate: Item {
                    required property int index
                    width: weekGrid.dayWidth
                    height: weekHeader.height
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: weekGrid.em * 0.08
                        radius: Config.barRounding * 0.4
                        color: Qt.alpha(weekGrid.palette.menuAccentColor, 0.055)
                        visible: Qt.formatDate(weekGrid.dateForDay(index), "yyyy-MM-dd") === weekGrid.workspace.selectedKey
                    }
                    Column {
                        anchors.left: parent.left
                        anchors.leftMargin: weekGrid.em * 0.48
                        anchors.verticalCenter: parent.verticalCenter
                        spacing: weekGrid.em * 0.05
                        Text {
                            width: weekGrid.dayWidth - weekGrid.em * 0.6
                            text: Qt.formatDate(weekGrid.dateForDay(index), "ddd").toUpperCase()
                            color: weekGrid.palette.menuAltColor
                            font.family: Config.fontFamily
                            font.pixelSize: Config.fontSizeMedium * 0.68
                            font.weight: Font.DemiBold
                        }
                        Text {
                            width: weekGrid.dayWidth - weekGrid.em * 0.6
                            text: Qt.formatDate(weekGrid.dateForDay(index), "d")
                            color: Qt.formatDate(weekGrid.dateForDay(index), "yyyy-MM-dd") === weekGrid.workspace.selectedKey ? weekGrid.palette.menuAccentColor : weekGrid.palette.menuTextColor
                            font.family: Config.fontFamily
                            font.pixelSize: Config.fontSizeMedium * 0.88
                            font.weight: Qt.formatDate(weekGrid.dateForDay(index), "yyyy-MM-dd") === weekGrid.workspace.selectedKey ? Font.Bold : Font.DemiBold
                        }
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: weekGrid.workspace.selectDate(weekGrid.dateForDay(index))
                    }
                }
            }
        }

        Item {
            id: allDayTrack
            width: parent.width
            height: weekGrid.allDayHeight
            Text {
                width: weekGrid.gutter
                height: parent.height
                text: "ALL DAY"
                color: weekGrid.palette.menuAltColor
                font.family: Config.fontFamily
                font.pixelSize: Config.fontSizeMedium * 0.62
                font.weight: Font.DemiBold
                verticalAlignment: Text.AlignVCenter
            }
            Repeater {
                model: weekGrid.allDaySlots
                delegate: WorkspaceEventChip {
                    required property var modelData
                    x: weekGrid.gutter + modelData.start * weekGrid.dayWidth + weekGrid.em * 0.08
                    y: weekGrid.em * 0.2 + modelData.lane * weekGrid.em * 1.3
                    width: Math.max(0, (modelData.end - modelData.start) * weekGrid.dayWidth - weekGrid.em * 0.16)
                    height: weekGrid.em * 1.1
                    title: modelData.event.title
                    accent: weekGrid.workspace.colorFor(modelData.event)
                    palette: weekGrid.palette
                    onClicked: weekGrid.workspace.selectEvent(modelData.event)
                }
            }
            Repeater {
                model: 8
                delegate: Rectangle {
                    required property int index
                    x: weekGrid.gutter + index * weekGrid.dayWidth
                    width: 1
                    height: parent.height
                    color: Qt.alpha(weekGrid.palette.menuAltColor, index === 0 || index === 7 ? 0.2 : 0.12)
                }
            }
        }

        Item {
            id: timelineViewport
            width: parent.width
            height: Math.max(0, parent.height - weekHeader.height - allDayTrack.height - weekGrid.em * 0.7)

            Flickable {
                id: timeline
                anchors.fill: parent
                contentWidth: width
                contentHeight: weekGrid.timelineHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                flickableDirection: Flickable.VerticalFlick
                interactive: contentHeight > height

                Item {
                    id: timelineCanvas
                    width: timeline.width
                    height: timeline.contentHeight

                    Repeater {
                        model: 7
                        delegate: Rectangle {
                            required property int index
                            x: weekGrid.gutter + index * weekGrid.dayWidth
                            width: weekGrid.dayWidth
                            height: timelineCanvas.height
                            color: Qt.formatDate(weekGrid.dateForDay(index), "yyyy-MM-dd") === weekGrid.workspace.selectedKey ? Qt.alpha(weekGrid.palette.menuAccentColor, 0.035) : "transparent"
                        }
                    }

                    Repeater {
                        model: weekGrid.hourCount + 1
                        delegate: Rectangle {
                            required property int index
                            x: weekGrid.gutter
                            y: index * weekGrid.hourHeight
                            width: timelineCanvas.width - weekGrid.gutter
                            height: 1
                            color: Qt.alpha(weekGrid.palette.menuAltColor, index % 3 === 0 ? 0.19 : 0.075)
                        }
                    }
                    Repeater {
                        model: weekGrid.hourCount
                        delegate: Text {
                            required property int index
                            x: 0
                            y: Math.max(0, index * weekGrid.hourHeight - height / 2)
                            width: weekGrid.gutter - weekGrid.em * 0.45
                            height: weekGrid.em * 0.9
                            text: (weekGrid.firstHour + index < 10 ? "0" : "") + (weekGrid.firstHour + index) + ":00"
                            color: weekGrid.palette.menuAltColor
                            font.family: Config.fontFamily
                            font.pixelSize: Config.fontSizeMedium * 0.68
                            horizontalAlignment: Text.AlignRight
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                    Repeater {
                        model: 7
                        delegate: Item {
                            required property int index
                            readonly property date dayDate: weekGrid.dateForDay(index)
                            readonly property string dayKey: Qt.formatDate(dayDate, "yyyy-MM-dd")
                            readonly property var dayEvents: weekGrid.timedEventsFor(dayKey)
                            x: weekGrid.gutter + index * weekGrid.dayWidth
                            width: weekGrid.dayWidth
                            height: timelineCanvas.height

                            Repeater {
                                model: parent.dayEvents
                                delegate: Rectangle {
                                    required property var modelData
                                    readonly property var event: modelData.event
                                    x: modelData.lane * (parent.width / modelData.laneCount) + weekGrid.em * 0.06
                                    y: (modelData.start - weekGrid.firstHour * 60) / 60 * weekGrid.hourHeight + weekGrid.em * 0.06
                                    width: parent.width / modelData.laneCount - weekGrid.em * 0.12
                                    height: Math.max(weekGrid.em * 1.4, (modelData.end - modelData.start) / 60 * weekGrid.hourHeight - weekGrid.em * 0.12)
                                    radius: Config.barRounding * 0.3
                                    color: Qt.alpha(Theme.palette[weekGrid.workspace.colorFor(event)] ?? weekGrid.palette.menuAccentColor, 0.2)
                                    border.color: Qt.alpha(Theme.palette[weekGrid.workspace.colorFor(event)] ?? weekGrid.palette.menuAccentColor, 0.45)
                                    border.width: 1
                                    clip: true
                                    Column {
                                        anchors.fill: parent
                                        anchors.margins: weekGrid.em * 0.12
                                        spacing: 0
                                        Text {
                                            width: parent.width
                                            height: weekGrid.em * 0.68
                                            text: event.local_start.slice(11, 16)
                                            color: Theme.palette[weekGrid.workspace.colorFor(event)] ?? weekGrid.palette.menuAccentColor
                                            font.family: Config.fontFamily
                                            font.pixelSize: Config.fontSizeMedium * 0.58
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            width: parent.width
                                            height: Math.max(weekGrid.em * 0.5, parent.height - weekGrid.em * 0.68)
                                            text: event.title
                                            color: weekGrid.palette.menuTextColor
                                            font.family: Config.fontFamily
                                            font.pixelSize: Config.fontSizeMedium * 0.68
                                            font.weight: Font.DemiBold
                                            elide: Text.ElideRight
                                            wrapMode: Text.NoWrap
                                        }
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: weekGrid.workspace.selectEvent(event)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            VerticalScrollFades {
                anchors.fill: parent
                z: 5
                flickable: timeline
                fadeColor: weekGrid.palette.menuSurfaceColor
                fadeHeight: weekGrid.em * 1.1
            }
        }
    }

    Repeater {
        visible: weekGrid.visible
        model: 8
        delegate: Rectangle {
            required property int index
            visible: weekGrid.visible
            x: weekGrid.leftInset + weekGrid.gutter + index * weekGrid.dayWidth
            y: weekHeader.height + weekGrid.em * 0.7 + allDayTrack.height + weekGrid.em * 0.35
            width: 1
            height: Math.max(0, timelineViewport.height)
            z: 6
            color: Qt.alpha(weekGrid.palette.menuAltColor, index === 0 || index === 7 ? 0.2 : 0.12)
        }
    }
}
