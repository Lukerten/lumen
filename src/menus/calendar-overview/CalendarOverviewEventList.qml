import QtQuick
import "../../core"
import ".."

Item {
    id: root

    required property var events
    required property date now
    required property string todayKey
    required property int currentEventIndex
    required property int nextEventIndex
    required property var eventColorFunction
    required property var durationLabelFunction
    required property bool loading
    required property string status
    required property var palette
    readonly property real em: Config.fontSizeMedium

    ListView {
        id: eventList
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.events
        delegate: CalendarOverviewEvent {
            required property int index
            required property var modelData
            width: ListView.view.width
            height: root.em * 3.5
            event: modelData
            past: !modelData.all_day && modelData.local_end <= Qt.formatDateTime(root.now, "yyyy-MM-ddTHH:mm:ss")
            firstEvent: index === 0
            lastEvent: index === root.events.length - 1
            eventColor: root.eventColorFunction(modelData)
            metadata: (modelData.calendar_name || modelData.calendar_id) + " · " + (index === root.currentEventIndex ? "until " + modelData.local_end.slice(11, 16) : root.durationLabelFunction(modelData)) + (index === root.currentEventIndex ? "  ·  NOW" : "")
            timeLabel: modelData.local_start.slice(0, 10) < root.todayKey ? "Continues" : modelData.all_day ? "All day" : modelData.local_start.slice(11, 16)
            highlighted: index === root.currentEventIndex || index === root.nextEventIndex
            highlightColor: index === root.currentEventIndex ? Qt.alpha(root.eventColorFunction(modelData), 0.11) : Qt.alpha(root.palette.menuAccentColor, 0.07)
            textColor: root.palette.menuTextColor
            mutedColor: root.palette.menuAltColor
        }
    }

    VerticalScrollFades {
        anchors.fill: parent
        z: 2
        flickable: eventList
        fadeColor: root.palette.menuSurfaceColor
        fadeHeight: root.em * 1.2
    }

    Text {
        anchors.fill: parent
        visible: !root.loading && root.events.length === 0
        text: root.status || "No events today"
        color: root.status ? Theme.palette.base08 : root.palette.menuAltColor
        font.family: Config.fontFamily
        font.pixelSize: Config.fontSizeMedium
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
