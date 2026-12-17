import QtQuick
import Quickshell
import "../../core"
import "../../menus"

Text {
    id: root

    property var style: ({})
    property string monitorName: ""

    SystemClock {
        id: clock

        precision: SystemClock.Minutes
    }

    readonly property date now: {
        clock.date;
        Sleep.wakeCount;
        return new Date();
    }

    text: Qt.formatDateTime(root.now, "ddd dd.MMM  HH:mm")
    font.family: style.family
    font.pixelSize: style.pixelSize
    color: style.color
    elide: Text.ElideRight
    width: Math.min(metrics.advanceWidth, style.maxWidth)

    TextMetrics {
        id: metrics

        font: root.font
        text: root.text
    }

    Loader {
        id: calendarMenu

        active: Config.serviceEnable("calendar")
        sourceComponent: Component {
            CalendarOverviewMenu {
                onOpenCalendarRequested: date => {
                    calendarMenu.item?.close();
                    Actions.run("lumen-calendar --date " + date);
                }
            }
        }
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "clock"
        leftBuiltIn: () => calendarMenu.item?.toggle()
    }
}
