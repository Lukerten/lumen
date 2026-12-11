import QtQuick
import "../../core"
import ".."

Menu {
    id: root

    menuName: "calendar"
    contentPadding: root.em
    contentRightPadding: root.em * 1.5
    screenInset: root.em * 1.5
    openingDuration: Math.max(Motion.duration, 160)
    openingScale: 0.9

    property date currentMonth: {
        const now = new Date();
        return new Date(now.getFullYear(), now.getMonth(), 1);
    }
    property date selectedDate: new Date()

    readonly property real em: Config.fontSizeMedium
    readonly property real gap: root.em * 0.75
    readonly property real dividerWidth: Math.max(1, root.em / 14)
    readonly property real preferredContentWidth: dates.implicitWidth + root.gap + root.dividerWidth + agenda.implicitWidth
    readonly property real preferredContentHeight: Math.max(dates.implicitHeight, agenda.implicitHeight)

    function changeMonth(amount) {
        root.currentMonth = new Date(root.currentMonth.getFullYear(), root.currentMonth.getMonth() + amount, 1);
        if (root.selectedDate.getMonth() !== root.currentMonth.getMonth() || root.selectedDate.getFullYear() !== root.currentMonth.getFullYear())
            root.selectedDate = root.currentMonth;
    }

    onOpenedChanged: if (opened)
        goToToday()

    function goToToday() {
        const today = new Date();
        root.currentMonth = new Date(today.getFullYear(), today.getMonth(), 1);
        root.selectedDate = today;
    }

    Item {
        anchors.fill: parent
        implicitWidth: root.preferredContentWidth
        implicitHeight: root.preferredContentHeight

        CalendarAgenda {
            id: source
            opened: root.opened
            firstDay: Qt.formatDate(dates.calendarDays[0].date, "yyyy-MM-dd")
        }

        Row {
            anchors.fill: parent
            spacing: root.gap

            CalendarDates {
                id: dates

                width: implicitWidth
                height: parent.height
                currentMonth: root.currentMonth
                selectedDate: root.selectedDate
                eventsByDay: source.days
                textColor: root.menuTextColor
                accentColor: root.menuAccentColor
                altColor: root.menuAltColor
                backgroundColor: root.menuSurfaceColor
                backgroundAccentColor: root.menuAccentSurfaceColor
                backgroundAltColor: root.menuAltSurfaceColor

                onMonthRequested: amount => root.changeMonth(amount)
                onDateSelected: date => root.selectedDate = date
                onTodayRequested: root.goToToday()
            }

            Rectangle {
                width: root.dividerWidth
                height: parent.height
                color: root.menuAccentSurfaceColor
            }

            UpcomingEvents {
                id: agenda

                width: implicitWidth
                height: parent.height
                date: root.selectedDate
                events: source.days[Qt.formatDate(root.selectedDate, "yyyy-MM-dd")] ?? []
                status: source.readStatus || source.syncStatus
                loading: source.loading && !source.days[Qt.formatDate(root.selectedDate, "yyyy-MM-dd")]
                syncing: source.syncing
                onSyncRequested: source.syncNow()
                textColor: root.menuTextColor
                accentColor: root.menuAccentColor
                backgroundAccentColor: root.menuAccentSurfaceColor
            }
        }
    }
}
