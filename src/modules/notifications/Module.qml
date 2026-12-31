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
            trigger: control
        }
    }

    ClickArea {
        id: control

        property int pressedKey: 0
        property bool menuOpen: false

        anchors.fill: parent
        moduleName: "notifications"
        accessibleName: NotificationRuntime.zen ? "Notifications, Zen mode on" : "Notifications"
        leftBuiltIn: () => menu.item?.toggle()
        rightBuiltIn: () => NotificationRuntime.toggleZen()
        activeFocusOnTab: enabled && !menuOpen

        function activates(key) {
            return key === Qt.Key_Return || key === Qt.Key_Enter || key === Qt.Key_Space;
        }

        function activate() {
            dispatch("left", leftBuiltIn);
        }

        Accessible.onPressAction: activate()
        onActiveFocusChanged: if (!activeFocus)
            pressedKey = 0

        Keys.onPressed: event => {
            if (!activates(event.key))
                return;
            event.accepted = true;
            if (!event.isAutoRepeat)
                pressedKey = event.key;
        }
        Keys.onReleased: event => {
            if (!activates(event.key))
                return;
            event.accepted = true;
            if (event.isAutoRepeat || pressedKey !== event.key)
                return;
            pressedKey = 0;
            activate();
        }
        Keys.onEscapePressed: event => {
            event.accepted = menu.item?.opened ?? false;
            if (event.accepted)
                menu.item.close();
        }
    }

    Rectangle {
        anchors.fill: parent
        visible: control.activeFocus
        color: "transparent"
        border.color: root.color
        border.width: 2
        radius: Config.rounding
    }
}
