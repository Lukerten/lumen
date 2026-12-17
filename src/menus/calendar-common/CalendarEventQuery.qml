import QtQuick

QtObject {
    id: root

    property var events: []
    property var calendars: []

    function eventsOnDate(dateKey) {
        return root.events.filter(event => {
            const calendar = root.calendars.find(item => item.id === event.calendar_id);
            const startDate = event.local_start.slice(0, 10);
            const endDate = event.local_end.slice(0, 10);
            const includesDate = event.all_day ? startDate <= dateKey && endDate > dateKey : startDate <= dateKey && event.local_end > dateKey + "T00:00:00";
            return (!calendar || calendar.visible) && includesDate;
        });
    }

    function allDayEventsOverlappingRange(startKey, endKey) {
        return root.events.filter(event => {
            if (!event.all_day)
                return false;
            const calendar = root.calendars.find(item => item.id === event.calendar_id);
            return (!calendar || calendar.visible) && event.local_start.slice(0, 10) < endKey && event.local_end.slice(0, 10) > startKey;
        });
    }
}
