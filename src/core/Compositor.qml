pragma Singleton

import QtQuick
import Quickshell.Hyprland

QtObject {
    readonly property string focusedMonitorName: Hyprland.focusedMonitor?.name ?? ""

    readonly property Connections specialListener: Connections {
        target: Hyprland

        function onRawEvent(event) {
            if (event.name === "activespecial")
                Hyprland.refreshMonitors();
        }
    }

    function monitorFor(screen) {
        return Hyprland.monitorFor(screen);
    }

    function monitorNamed(name) {
        return Hyprland.monitors.values.find(m => m.name === name) ?? null;
    }

    function workspacesOn(monitorName) {
        return Hyprland.workspaces.values.filter(workspace => workspace.monitor?.name === monitorName && !workspace.name.startsWith("special:")).sort((a, b) => a.id - b.id);
    }

    function activate(workspace) {
        workspace.activate();
    }

    function autoDocks(monitor) {
        return hasTiledWindow(monitor) || specialShown(monitor);
    }

    function hasTiledWindow(monitor) {
        const windows = monitor?.activeWorkspace?.toplevels.values ?? [];
        return windows.some(window => !isFloating(window));
    }

    function isFloating(toplevel) {
        return toplevel.lastIpcObject?.floating === true;
    }

    function specialShown(monitor) {
        return (monitor?.lastIpcObject?.specialWorkspace?.name ?? "") !== "";
    }
}
