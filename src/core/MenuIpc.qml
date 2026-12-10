import QtQuick
import Quickshell.Io

Item {
    IpcHandler {
        target: "menus"

        function open(menuName: string): string {
            const menu = MenuPlacement.menuForScreen(menuName, Compositor.focusedMonitorName);
            if (menu === null)
                return "menu not found";

            menu.open();
            return menu.opened ? "open" : "menu unavailable";
        }

        function close(menuName: string): string {
            const menu = MenuPlacement.menuForScreen(menuName, Compositor.focusedMonitorName);
            if (menu === null)
                return "menu not found";

            menu.close();
            return "closed";
        }
    }
}
