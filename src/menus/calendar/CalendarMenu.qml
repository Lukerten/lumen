import QtQuick
import Quickshell
import "../../core"
import ".."

Menu {
    id: root

    signal newEventRequested(string date)
    signal openCalendarRequested(string date)

    menuName: "calendar"
    menuHeight: "fit"
    contentPadding: root.em * 1.2
    contentRightPadding: contentPadding
    screenInset: root.em * 1.5
    reserveHeight: root.em * 15.6

    readonly property real em: Config.fontSizeMedium
    readonly property real rowHeight: root.em * 3.5
    readonly property real preferredContentWidth: root.em * 26
    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    CalendarOverviewData {
        id: data
        opened: root.opened
    }

    readonly property date now: clock.date
    readonly property string todayKey: Qt.formatDate(root.now, "yyyy-MM-dd")
    onTodayKeyChanged: if (root.opened)
        Qt.callLater(data.refresh)
    readonly property var todayEvents: data.events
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
    readonly property string nextCountdown: {
        if (data.loading || data.status || root.nextEventIndex < 0)
            return "";
        const nextStart = root.todayEvents[root.nextEventIndex].local_start;
        const minutes = Math.ceil((new Date(nextStart) - root.now) / 60000);
        return "Next in " + root.formatDuration(minutes);
    }
    readonly property real maxListHeight: Math.max(root.em * 2.8, Math.min(root.em * 7, root.availableHeight - root.em * 7.5))
    readonly property real listHeight: Math.min(Math.max(root.em * 2.8, root.todayEvents.length * root.rowHeight), root.maxListHeight)
    readonly property real preferredContentHeight: content.implicitHeight

    function eventColor(event) {
        return Theme.palette[event.color_slot] ?? root.menuAccentColor;
    }

    function formatDuration(minutes) {
        const days = Math.floor(minutes / 1440);
        const hours = Math.floor(minutes % 1440 / 60);
        const rest = minutes % 60;
        return [days && days + " d", hours && hours + " h", rest && rest + " min"].filter(Boolean).join(" ") || "0 min";
    }

    Item {
        anchors.fill: parent
        implicitWidth: root.preferredContentWidth
        implicitHeight: root.preferredContentHeight

        Column {
            id: content
            width: parent.width
            spacing: root.em * 0.5

            CalendarOverviewHeader {
                width: parent.width
                now: root.now
                countdownText: root.nextCountdown
                textColor: root.menuTextColor
                mutedColor: root.menuAltColor
                hoverSurfaceColor: root.menuAltSurfaceColor
                onCloseRequested: root.close()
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
                loading: data.loading
                status: data.status
                textColor: root.menuTextColor
                mutedColor: root.menuAltColor
                accentColor: root.menuAccentColor
                surfaceColor: root.menuSurfaceColor
            }

            CalendarOverviewFooter {
                width: parent.width
                accentColor: root.menuAccentColor
                mutedColor: root.menuAltColor
                date: root.todayKey
                onNewEventRequested: date => root.newEventRequested(date)
                onOpenCalendarRequested: date => root.openCalendarRequested(date)
            }
        }
    }
}
