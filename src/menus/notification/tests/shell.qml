import QtQuick
import QtTest
import Quickshell
import "core"
import "notify"
import "modules/notifications" as Notifications

ShellRoot {
    FloatingWindow {
        id: bar

        property string monitorName: "test"
        property bool docked: true
        property var activeMenu: null
        property bool integratedMenuOpen: false
        property color integratedMenuSurface
        property Item menuHostItem: host
        property Item menuAnchorItem: trigger

        implicitWidth: screen.width
        implicitHeight: screen.height

        Item {
            id: host
            anchors.fill: parent
        }

        Notifications.Module {
            id: trigger
            monitorName: bar.monitorName
            style: ({
                    family: "sans",
                    pixelSize: 16,
                    color: "white"
                })
        }

        NotificationCard {
            id: imageCard

            visible: false
            popupVisible: false
            notification: bar.entry(60, "Chat")
            runtime: NotificationRuntime
        }

        TestCase {
            id: keys
            when: false
        }

        Component.onCompleted: {
            MenuPlacement.registerBar(bar);
            Qt.callLater(run);
        }

        function check(condition, message) {
            if (!condition)
                throw new Error(message);
        }

        function find(item, name) {
            if (item.Accessible.name === name || item.text === name && item.clicked !== undefined)
                return item;
            for (const child of item.children) {
                const match = find(child, name);
                if (match)
                    return match;
            }
            return null;
        }

        function findGroup(item, prefix) {
            if (item.Accessible.name.startsWith(prefix))
                return item;
            for (const child of item.children) {
                const match = findGroup(child, prefix);
                if (match)
                    return match;
            }
            return null;
        }

        function entry(id, appName) {
            return {
                id,
                appName,
                hints: {},
                receivedAtMs: 1,
                urgency: "normal",
                summary: "Entry " + id,
                body: "A test notification",
                actions: []
            };
        }

        function checkActivation(menu) {
            const control = find(trigger, "Notifications");
            menu.open();
            keys.wait(20);
            check(find(host, "Notification list").activeFocus, "Keyboard entry must focus the list");
            check(!control.activeFocusOnTab, "The bar control must leave the tab order while the menu is open");
            keys.wait(20);
            keys.keyClick(Qt.Key_Escape);
            check(!menu.opened && control.activeFocus && control.activeFocusOnTab, "Escape must restore focus and tab access to the bar control");
        }

        function checkGroupCancel(menu) {
            menu.open();
            keys.wait(20);
            const header = findGroup(host, "Expand Chat");
            check(header !== null, "Groups must start collapsed");
            check(header.Accessible.name.includes("2 new"), "Group accessible name must include new count");
            check(findGroup(host, "Collapse Chat") === null, "Group contents must start collapsed");
            header.clicked();
            check(findGroup(host, "Collapse Chat").Accessible.name.includes("0 new"), "Opening a group reviews its activation snapshot");
            NotificationRuntime.activeItems = NotificationRuntime.activeItems.concat(entry(4, "Chat"));
            check(findGroup(host, "Collapse Chat").Accessible.name.includes("1 new"), "Arrivals while expanded remain new");
            menu.close();
            menu.open();
            keys.wait(20);
            keys.keyClick(Qt.Key_Tab);
            keys.keyClick(Qt.Key_Tab);
            keys.keyClick(Qt.Key_Tab);
            const group = find(host, "Clear group: Chat");
            check(group.activeFocus && group.visualFocus, "Tab must expose a visible focus ring on Clear group");
            check(group.width === group.height && group.width >= 28, "Group clear button must keep a usable square hit area");
            check(group.text === "", "Group clear must use the trash glyph");
            check(!find(host, "2 saved"), "Notification header must not show a saved-count badge");
            keys.keyClick(Qt.Key_Space);
            check(menu.clearRequest?.items.length === 3, "Group prompt must capture only the group's notifications");
            const cancel = find(host, "Cancel");
            check(cancel.activeFocus, "Confirmation must give Cancel initial focus");
            keys.keyClick(Qt.Key_Tab);
            check(find(host, "Clear 3 notifications").activeFocus, "Tab must reach the explicit confirmation");
            keys.keyClick(Qt.Key_Tab);
            check(cancel.activeFocus, "Tab must stay in the confirmation");
            keys.keyClick(Qt.Key_Escape);
            check(menu.clearRequest === null && group.activeFocus, "Escape must cancel and restore focus");
        }

        function checkGroupConfirm(menu) {
            keys.keyClick(Qt.Key_Space);
            keys.keyClick(Qt.Key_Tab);
            keys.keyClick(Qt.Key_Space);
            check(menu.clearRequest === null && find(host, "Notification list").activeFocus, "Group confirm must return focus to the list");
        }

        function checkPointerActions(menu) {
            const control = find(trigger, "Notifications");
            keys.mouseClick(control);
            check(menu.opened, "Left click must still open the center");
            keys.mouseClick(control, undefined, undefined, Qt.RightButton);
            check(menu.opened, "Right click must not toggle the drawer");
            keys.mouseClick(control, undefined, undefined, Qt.MiddleButton);
            check(menu.opened, "Middle override must not toggle the drawer");
            keys.mouseClick(control);
            check(!menu.opened, "Left click must still close the center");
        }

        function checkLeftOverride(menu) {
            Config.moduleDefaults.notifications["click-left"] = "notifyctl gesture left";
            const control = find(trigger, "Notifications");
            control.forceActiveFocus(Qt.TabFocusReason);
            keys.keyClick(Qt.Key_Return);
            keys.keyClick(Qt.Key_Space);
            keys.mouseClick(control);
            check(!menu.opened, "Keyboard and pointer must both honor a left-click override");
            delete Config.moduleDefaults.notifications["click-left"];
        }

        function checkClearSnapshot(menu) {
            find(host, "Clear all").forceActiveFocus(Qt.TabFocusReason);
            check(find(host, "Clear all").activeFocus, "Clear all must be reachable");
            keys.keyClick(Qt.Key_Space);
            NotificationRuntime.activeItems = [entry(4, "Chat")].concat(NotificationRuntime.activeItems);
            check(menu.clearRequest?.items.length === 4, "New arrivals must not expand the approved count");
            keys.keyClick(Qt.Key_Tab);
            keys.keyClick(Qt.Key_Space);
            check(menu.clearRequest === null && find(host, "Notification list").activeFocus, "Confirm must return focus to the list");
        }

        function checkScroll(menu) {
            NotificationRuntime.historyItems = Array.from({
                length: 30
            }, (_, index) => entry(10 + index, "Overflow"));
            findGroup(host, "Expand Overflow").clicked();
            keys.wait(20);
            const list = find(host, "Notification list");
            const first = findGroup(host, "Collapse Overflow");
            const last = find(host, "Clear Entry 10");
            check(list.scrolling, "Test notifications must overflow the list");
            keys.keyClick(Qt.Key_End);
            check(first.mapToItem(list, 0, 0).y < 0, "End must scroll the focused list");
            first.forceActiveFocus(Qt.TabFocusReason);
            check(first.activeFocus && first.mapToItem(list, 0, 0).y >= 0, "Tab must reveal a focused group above the viewport");
            last.forceActiveFocus(Qt.TabFocusReason);
            const bottom = last.mapToItem(list, 0, last.height).y;
            check(bottom <= list.height + 0.01, `Focused row must be revealed inside the viewport (${bottom} <= ${list.height})`);
            const card = last.parent.parent.parent;
            check(card.actionFocused && card.border.color === menu.menuAccentColor, "Focusing a notification action must highlight the full notification card");
            keys.keyClick(Qt.Key_Space);
            check(menu.clearRequest === null && list.activeFocus, "Individual clear must stay immediate and recover focus");
        }

        function checkUpdatedList(menu) {
            findGroup(host, "Collapse Overflow").forceActiveFocus(Qt.TabFocusReason);
            NotificationRuntime.historyItems = [];
            keys.wait(20);
            check(find(host, "Notification list").activeFocus, "Focus must return to the list when its focused group disappears");
            keys.keyClick(Qt.Key_Escape);
            check(!menu.opened, "Escape must still work after an update");
        }

        function checkCenterDelivery(menu) {
            const first = Object.assign(entry(50, "Chat"), {
                generation: "1",
                lifecycle: "ready"
            });
            const next = Object.assign(entry(51, "Chat"), {
                generation: "1",
                lifecycle: "ready"
            });
            const held = Object.assign(entry(52, "Chat"), {
                generation: "1",
                lifecycle: "held"
            });
            const send = (notifications, held, retained) => NotificationRuntime.applySnapshot(JSON.stringify({
                    type: "snapshot",
                    notifications,
                    held,
                    retained
                }));

            menu.open();
            send([first], [held], []);
            check(NotificationRuntime.centerItems.length === 2, "Open center must receive new notifications immediately");
            check(NotificationRuntime.popupModel.count === 0, "Open center must suppress popups");
            menu.close();
            check(NotificationRuntime.popupModel.count === 0, "Closing must not replay entries pending acknowledgment");

            const retained = Object.assign({}, first, {
                lifecycle: "retained"
            });
            const retainedHeld = Object.assign({}, held, {
                lifecycle: "retained"
            });
            send([next], [], [retained, retainedHeld]);
            check(NotificationRuntime.popupModel.count === 1, "New entries must use popups again after closing");

            NotificationRuntime.invokeAction(next, "-open");
            NotificationRuntime.historyItems = [entry(49, "Chat")];
            send([next], [], []);
            check(NotificationRuntime.historyItems.length === 1, "Live-only updates must keep cached history");
            NotificationRuntime.applySnapshot('{"type":"disconnected"}');
            check(!NotificationRuntime.connected && NotificationRuntime.popupModel.count === 0 && NotificationRuntime.centerItems.length === 0, "Owner loss must clear all cached state");
        }

        function checkPopupImage() {
            const imageEntry = Object.assign(entry(60, "Chat"), {
                generation: "1",
                hasImage: true
            });
            imageCard.notification = imageEntry;
            keys.tryVerify(() => imageCard.imageData.startsWith("data:image/png;base64,"), 2000, "Popup must load the image for its generation");
            imageCard.notification = Object.assign({}, imageEntry, {
                lifecycle: "presented"
            });
            keys.wait(20);
            check(imageCard.imageData.length > 0, "Unrelated popup updates must retain a fetched image");
        }

        function run() {
            try {
                NotificationRuntime.connected = true;
                NotificationRuntime.activeItems = [entry(3, "Chat"), entry(2, "Chat"), entry(1, "Calendar")];
                const menu = MenuPlacement.menuForScreen("notification", monitorName);
                checkPointerActions(menu);
                checkActivation(menu);
                checkLeftOverride(menu);
                checkGroupCancel(menu);
                checkGroupConfirm(menu);
                checkClearSnapshot(menu);
                checkScroll(menu);
                checkUpdatedList(menu);
                checkCenterDelivery(menu);
                checkPopupImage();
                keys.wait(100);
                console.log("notification keyboard checks passed");
            } catch (error) {
                console.error(error, error.stack);
            } finally {
                Qt.callLater(Qt.quit);
            }
        }
    }
}
