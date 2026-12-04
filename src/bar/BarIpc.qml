import QtQuick
import Quickshell.Io
import "../core"

Item {
    id: root

    required property DockOverrides overrides
    required property BarVisibility visibility

    IpcHandler {
        target: "bar"

        function dock(): void {
            root.overrides.setMode(Compositor.focusedMonitorName, root.overrides.docked);
        }

        function undock(): void {
            root.overrides.setMode(Compositor.focusedMonitorName, root.overrides.floating);
        }

        function toggleDock(): string {
            const monitorName = Compositor.focusedMonitorName;
            const monitor = Compositor.monitorNamed(monitorName);
            const shownDocked = Compositor.specialShown(monitor) || root.overrides.isDocked(monitorName, Compositor.autoDocks(monitor));
            root.overrides.setMode(monitorName, shownDocked ? root.overrides.floating : root.overrides.docked);
            return root.overrides.modeOf(monitorName);
        }

        function hide(): void {
            root.visibility.setHidden(Compositor.focusedMonitorName, true);
        }

        function show(): void {
            root.visibility.setHidden(Compositor.focusedMonitorName, false);
        }

        function toggleVisibility(): string {
            const monitorName = Compositor.focusedMonitorName;
            const hidden = !root.visibility.isHidden(monitorName);
            root.visibility.setHidden(monitorName, hidden);
            return hidden ? "hidden" : "shown";
        }

        function isHidden(): bool {
            return root.visibility.isHidden(Compositor.focusedMonitorName);
        }
    }
}
