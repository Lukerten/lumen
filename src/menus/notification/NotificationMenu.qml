import QtQuick
import Quickshell
import "../../core"
import "../../notify"
import ".."

Menu {
    id: root

    menuName: "notification"
    defaultAlignment: "right"
    defaultHeight: "full"
    contentPadding: em * 1.35

    readonly property real em: Config.fontSizeMedium
    readonly property int small: Math.max(12, Math.round(em * 0.85))
    readonly property int count: NotificationRuntime.centerItems.length
    property Item trigger: null
    property var clearRequest: null
    property var reviewedEntries: new Set()
    property var expandedGroups: []
    readonly property var stacks: {
        if (!opened && !closing)
            return [];
        const groups = new Map();
        const items = NotificationRuntime.centerItems.slice().sort((a, b) => b.receivedAtMs - a.receivedAtMs || b.id - a.id);
        for (const item of items) {
            const name = item.appName.trim() || item.hints["desktop-entry"] || "Unknown app";
            const key = item.hints["desktop-entry"] || name;
            if (!groups.has(key))
                groups.set(key, {
                    key,
                    name,
                    items: []
                });
            groups.get(key).items.push(item);
        }
        return Array.from(groups.values(), group => {
            group.newCount = group.items.filter(item => !root.reviewedEntries.has(NotificationRuntime.entryKey(item))).length;
            return group;
        });
    }

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    function age(timestamp) {
        if (!timestamp)
            return "";
        const minutes = Math.floor((clock.date.getTime() - timestamp) / 60000);
        if (minutes < 1)
            return "now";
        if (minutes < 60)
            return minutes + " min";
        return minutes < 1440 ? Math.floor(minutes / 60) + " h" : Math.floor(minutes / 1440) + " d";
    }

    function requestClear(scope) {
        if (!root.opened || root.clearRequest || !scope.items.length)
            return;
        // Confirm only the IDs shown in the prompt, not notifications arriving later.
        root.clearRequest = {
            key: scope.key,
            name: scope.name,
            items: scope.items.slice()
        };
        confirmation.focusCancel();
    }

    function cancelClear() {
        const request = root.clearRequest;
        if (!request)
            return;
        root.clearRequest = null;
        if (!root.opened)
            return;
        const source = request.key === null ? clear : groups.clearButtonFor(request.key);
        if (source?.enabled)
            source.forceActiveFocus(Qt.TabFocusReason);
        else
            root.focusList();
    }

    function confirmClear() {
        if (!root.opened || !root.clearRequest)
            return;
        const items = root.clearRequest.items;
        root.clearRequest = null;
        root.focusList();
        NotificationRuntime.clearItems(items);
    }

    function focusList() {
        if (root.opened && !root.clearRequest)
            list.forceActiveFocus(Qt.TabFocusReason);
    }

    function reviewGroup(group) {
        const reviewed = new Set(root.reviewedEntries);
        group.items.forEach(item => reviewed.add(NotificationRuntime.entryKey(item)));
        root.reviewedEntries = reviewed;
    }

    function toggleGroup(group, expanded) {
        if (!expanded)
            root.reviewGroup(group);
        root.expandedGroups = expanded ? root.expandedGroups.filter(key => key !== group.key) : root.expandedGroups.concat(group.key);
    }

    Connections {
        target: root
        function onOpenedChanged() {
            if (root.opened) {
                Qt.callLater(() => {
                    root.focusList();
                    if (root.trigger)
                        root.trigger.menuOpen = true;
                });
                return;
            }
            root.clearRequest = null;
            if (root.trigger)
                root.trigger.menuOpen = false;
            root.trigger?.forceActiveFocus(Qt.TabFocusReason);
        }
    }

    Connections {
        target: NotificationRuntime
        function onConnectedChanged() {
            if (!NotificationRuntime.connected) {
                root.reviewedEntries = new Set();
                if (root.clearRequest)
                    root.cancelClear();
            }
        }
    }

    Item {
        anchors.fill: parent
        implicitWidth: root.em * 23
        implicitHeight: Math.max(header.height + list.contentHeight + footer.height, root.clearRequest ? confirmation.implicitHeight : 0)
        enabled: root.opened

        NotificationClearConfirmation {
            id: confirmation

            visible: root.clearRequest !== null
            width: parent.width
            panel: root
            request: root.clearRequest
            onCancelled: root.cancelClear()
            onConfirmed: root.confirmClear()
        }

        FocusScope {
            id: center

            anchors.fill: parent
            visible: root.clearRequest === null

            function recoverFocus() {
                if (center.Window.window?.activeFocusItem === center)
                    root.focusList();
            }

            Connections {
                target: center.Window.window
                function onActiveFocusItemChanged() {
                    if (target.activeFocusItem === center)
                        Qt.callLater(center.recoverFocus);
                }
            }

            Item {
                id: header
                width: parent.width
                height: root.em * 3.2

                Text {
                    id: title
                    width: Math.min(implicitWidth, Math.max(0, clear.x - root.em))
                    text: "Notifications"
                    font.family: Config.fontFamily
                    font.pixelSize: root.em * 1.3
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: root.small
                    font.bold: true
                    color: root.menuTextColor
                    elide: Text.ElideRight
                }

                NotificationButton {
                    id: clear
                    panel: root
                    anchors.right: parent.right
                    anchors.verticalCenter: title.verticalCenter
                    text: "Clear all"
                    enabled: root.count > 0
                    onClicked: root.requestClear({
                        key: null,
                        name: "",
                        items: NotificationRuntime.centerItems
                    })
                }

                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: root.menuAltSurfaceColor
                }
            }

            ScrollArea {
                id: list
                anchors.top: header.bottom
                anchors.bottom: footer.top
                width: parent.width
                // The list is a scroll target, not an action. Keep it
                // programmatically focusable for keyboard scrolling, but
                // don't add a non-action stop to normal Tab traversal.
                activeFocusOnTab: false
                Accessible.role: Accessible.Pane
                Accessible.name: "Notification list"

                Keys.onPressed: event => {
                    if (!list.activeFocus)
                        return;
                    const step = root.em * 2;
                    switch (event.key) {
                    case Qt.Key_Up:
                        list.scrollBy(-step);
                        break;
                    case Qt.Key_Down:
                        list.scrollBy(step);
                        break;
                    case Qt.Key_PageUp:
                        list.scrollBy(-list.height);
                        break;
                    case Qt.Key_PageDown:
                        list.scrollBy(list.height);
                        break;
                    case Qt.Key_Home:
                        list.scrollTo(0);
                        break;
                    case Qt.Key_End:
                        list.scrollTo(list.contentHeight);
                        break;
                    default:
                        return;
                    }
                    event.accepted = true;
                }

                Column {
                    width: parent.width
                    spacing: root.em
                    topPadding: root.em
                    bottomPadding: root.em

                    Text {
                        visible: root.count === 0
                        width: parent.width
                        height: visible ? root.em * 4 : 0
                        text: NotificationRuntime.connected ? "No notifications" : "Connecting to notifyd…"
                        font.family: Config.fontFamily
                        font.pixelSize: root.em
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                        color: root.menuAltColor
                    }

                    Repeater {
                        id: groups

                        function clearButtonFor(key) {
                            for (let index = 0; index < count; index++) {
                                const stack = itemAt(index);
                                if (stack?.group.key === key)
                                    return stack.clearButton;
                            }
                            return null;
                        }

                        model: root.stacks
                        delegate: NotificationStack {
                            required property var modelData
                            width: parent.width
                            panel: root
                            scrollArea: list
                            group: modelData
                            expanded: root.expandedGroups.includes(group.key)
                            onToggled: root.toggleGroup(group, expanded)
                        }
                    }
                }
            }

            Item {
                id: footer
                anchors.bottom: parent.bottom
                width: parent.width
                height: root.em * 2.8

                Rectangle {
                    width: parent.width
                    height: 1
                    color: root.menuAltSurfaceColor
                }

                NotificationButton {
                    id: zen
                    panel: root
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    enabled: NotificationRuntime.connected
                    ink: NotificationRuntime.zen ? root.menuAccentColor : root.menuAltColor
                    text: "Zen mode: " + (NotificationRuntime.zen ? "On" : "Off")
                    onClicked: NotificationRuntime.toggleZen()
                }
            }
        }
    }
}
