import QtQuick
import Quickshell
import "../../core"
import ".."

Menu {
    id: root

    signal newEventRequested(string date)
    signal openCalendarRequested(string date)

    menuName: "calendar-overview"
    contentPadding: root.em * 1.2
    contentRightPadding: contentPadding
    screenInset: root.em * 1.5

    readonly property real em: Config.fontSizeMedium
    readonly property real rowHeight: root.em * 3.5
    readonly property real preferredContentWidth: root.em * 26
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    readonly property date now: clock.date
    readonly property string todayKey: Qt.formatDate(root.now, "yyyy-MM-dd")
    onTodayKeyChanged: if (root.opened)
        Qt.callLater(data.refresh)
    readonly property var todayEvents: data.eventsOnDate(root.todayKey)
    readonly property int nextEventIndex: {
        const now = Qt.formatDateTime(root.now, "yyyy-MM-ddTHH:mm:ss");
        for (let i = 0; i < root.todayEvents.length; i++)
            if (!root.todayEvents[i].all_day && root.todayEvents[i].local_start > now)
                return i;
        return -1;
    }
    readonly property int currentEventIndex: {
        const now = Qt.formatDateTime(root.now, "yyyy-MM-ddTHH:mm:ss");
        for (let i = 0; i < root.todayEvents.length; i++) {
            const event = root.todayEvents[i];
            if (!event.all_day && event.local_start <= now && event.local_end > now)
                return i;
        }
        return -1;
    }
    readonly property real listHeight: Math.min(Math.max(root.em * 2.8, root.todayEvents.length * root.rowHeight), root.availableHeight - root.em * 12)
    readonly property real preferredContentHeight: content.implicitHeight

    function eventColor(event) {
        const index = data.calendars.findIndex(calendar => calendar.id === event.calendar_id);
        const calendar = index >= 0 ? data.calendars[index] : null;
        const fallback = ["base08", "base09", "base0A", "base0B", "base0C", "base0D", "base0E", "base0F"];
        const color = calendar?.color || fallback[Math.max(0, index) % fallback.length];
        return Theme.palette[color] ?? root.menuAccentColor;
    }

    function durationLabel(event) {
        if (event.all_day)
            return "All day";
        const minutes = Math.max(0, Math.round((new Date(event.local_end) - new Date(event.local_start)) / 60000));
        if (minutes >= 60 && minutes % 60 === 0)
            return (minutes / 60) + (minutes === 60 ? " hour" : " hours");
        return minutes + " minutes";
    }

    Item {
        anchors.fill: parent
        implicitWidth: root.preferredContentWidth
        implicitHeight: root.preferredContentHeight

        CalendarOverviewData {
            id: data
            width: 0
            height: 0
            visible: false
            opened: root.opened
        }

        Column {
            id: content
            width: parent.width
            spacing: root.em * 0.5

            CalendarOverviewHeader {
                width: parent.width
                palette: root
                now: root.now
                nextStart: !data.loading && !data.status && root.nextEventIndex >= 0 ? root.todayEvents[root.nextEventIndex].local_start : ""
            }

            CalendarOverviewEventList {
                width: parent.width
                height: root.listHeight
                events: root.todayEvents
                now: root.now
                todayKey: root.todayKey
                currentEventIndex: root.currentEventIndex
                nextEventIndex: root.nextEventIndex
                eventColorFunction: root.eventColor
                durationLabelFunction: root.durationLabel
                loading: data.loading
                status: data.status
                palette: root
            }

            CalendarOverviewFooter {
                width: parent.width
                palette: root
                date: root.todayKey
                onNewEventRequested: date => root.newEventRequested(date)
                onOpenCalendarRequested: date => root.openCalendarRequested(date)
            }
        }
    }
}
