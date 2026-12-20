import QtQuick
import "../../core"
import "../../menus"
import "../../notify"

Text {
    id: root

    property string monitorName: ""
    property var style: ({})

    text: NotificationRuntime.zen ? "󱙍" : "󰍡"
    font.family: root.style.family
    font.pixelSize: root.style.pixelSize
    color: root.style.color
    width: Math.max(implicitWidth, 24)
    height: Math.max(implicitHeight, 24)
    verticalAlignment: Text.AlignVCenter

    Loader {
        id: menu
        active: Config.serviceEnable("notify")
        sourceComponent: NotificationMenu {
            screenName: root.monitorName
        }
    }

    ClickArea {
        anchors.fill: parent
        moduleName: "notifications"
        accessibleName: NotificationRuntime.zen ? "Notifications, Zen mode on" : "Notifications"
        leftBuiltIn: () => menu.item?.toggle()
        rightBuiltIn: () => NotificationRuntime.toggleZen()
    }
}
