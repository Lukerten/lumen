pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io
import "../core"

Item {
    id: root

    visible: false
    width: 0
    height: 0

    readonly property var popupModel: notificationModel
    readonly property int popupLimit: Math.max(0, Config.notificationsMaxVisible)
    readonly property int popupOverflowCount: Math.max(0, popupCandidates.length - popupLimit)
    property var popupItems: []
    property var activeItems: []
    property var historyItems: []
    readonly property var centerItems: activeItems.concat(historyItems)
    readonly property bool centerOpen: PopupCoordinator.activePopup?.menuName === "notification" && PopupCoordinator.activePopup.opened
    readonly property var popupCandidates: centerOpen ? [] : popupItems.filter(item => !centerSeen.has(entryKey(item)))
    property var centerSeen: new Set()
    property bool zen: false
    property bool connected: false

    onPopupCandidatesChanged: updatePopupModel()
    onPopupLimitChanged: updatePopupModel()
    onCenterOpenChanged: acknowledgeCenterItems()

    function toggleZen() {
        if (connected)
            run(["notifyctl", "zen", "toggle"]);
    }

    function clearItems(items) {
        if (items.length)
            run(["notifyctl", "clear"].concat(items.map(item => String(item.id))));
    }

    function run(command) {
        Quickshell.execDetached(command);
    }

    function present(id) {
        run(["notifyctl", "presented", String(id), "--default-timeout-ms", String(Config.notificationsTimeout)]);
    }

    function dismiss(id) {
        run(["notifyctl", "dismiss", String(id)]);
    }

    function clear(id) {
        run(["notifyctl", "clear", String(id)]);
    }

    function invokeAction(entry, key) {
        run(["notifyctl", "action", String(entry.id), "--generation", String(entry.generation), "--", key]);
    }

    function entryKey(item) {
        return `${item.id}:${item.generation}`;
    }

    function acknowledgeCenterItems() {
        if (!centerOpen)
            return;

        const seen = centerSeen;
        const entries = [];
        for (const item of activeItems) {
            if ((item.lifecycle !== "ready" && item.lifecycle !== "held") || item.generation === undefined)
                continue;
            const key = entryKey(item);
            if (!seen.has(key)) {
                seen.add(key);
                entries.push(key);
            }
        }
        if (entries.length)
            run(["notifyctl", "seen-in-center"].concat(entries));
    }

    function applySnapshot(line) {
        let snapshot;
        try {
            snapshot = JSON.parse(line);
        } catch (error) {
            console.warn("lumen: invalid notification snapshot:", error);
            return;
        }

        if (snapshot.type === "disconnected") {
            reset();
            return;
        }
        if (snapshot.type !== "snapshot" || !Array.isArray(snapshot.notifications))
            return;

        zen = snapshot.zen === true;
        activeItems = snapshot.notifications.concat(snapshot.held ?? [], snapshot.retained ?? []);
        if (Array.isArray(snapshot.history))
            historyItems = snapshot.history;
        connected = true;
        popupItems = snapshot.notifications;
        const stillPending = activeItems.filter(item => item.lifecycle !== "retained" && centerSeen.has(entryKey(item)));
        centerSeen = new Set(stillPending.map(entryKey));
        acknowledgeCenterItems();
    }

    function reset() {
        connected = false;
        activeItems = [];
        historyItems = [];
        zen = false;
        centerSeen = new Set();
        popupItems = [];
    }

    function updatePopupModel() {
        const visibleCount = Math.min(popupCandidates.length, popupLimit);
        for (let index = 0; index < visibleCount; index++)
            updatePopupRow(index, popupCandidates[index]);
        if (notificationModel.count > visibleCount)
            notificationModel.remove(visibleCount, notificationModel.count - visibleCount);
    }

    function updatePopupRow(index, notification) {
        const row = findPopupRow(notification.id, index);
        const snapshotJson = JSON.stringify(notification);
        if (row < 0) {
            notificationModel.insert(index, {
                notificationId: notification.id,
                snapshotJson: snapshotJson
            });
            return;
        }
        if (row !== index)
            notificationModel.move(row, index, 1);
        notificationModel.setProperty(index, "snapshotJson", snapshotJson);
    }

    function findPopupRow(id, startIndex) {
        for (let row = startIndex; row < notificationModel.count; row++) {
            if (notificationModel.get(row).notificationId === id)
                return row;
        }
        return -1;
    }

    ListModel {
        id: notificationModel
    }

    Process {
        id: watcher

        command: ["notifyd", "--client"]
        running: Config.serviceEnable("notify")

        stdout: SplitParser {
            onRead: line => root.applySnapshot(line)
        }

        stderr: SplitParser {
            onRead: line => console.warn("notifyd --client:", line)
        }

        onExited: {
            root.reset();
            if (Config.serviceEnable("notify"))
                reconnect.start();
        }
    }

    Timer {
        id: reconnect

        interval: 1000
        onTriggered: if (Config.serviceEnable("notify"))
            watcher.running = true
    }
}
