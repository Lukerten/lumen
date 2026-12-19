pragma Singleton

import QtQuick

QtObject {
    id: root

    property var bars: ({})
    property var menus: ({})

    function registerBar(bar) {
        bars = Object.assign({}, bars, {
            [bar.monitorName]: bar
        });
    }

    function unregisterBar(bar) {
        if (bars[bar.monitorName] !== bar)
            return;

        const next = Object.assign({}, bars);
        delete next[bar.monitorName];
        bars = next;
    }

    function barForScreen(monitorName) {
        return bars[monitorName] ?? null;
    }

    function registerMenu(menuName, monitorName, menu) {
        const byMonitor = Object.assign({}, menus[menuName] ?? {}, {
            [monitorName]: menu
        });
        menus = Object.assign({}, menus, {
            [menuName]: byMonitor
        });
    }

    function unregisterMenu(menuName, monitorName, menu) {
        const byMonitor = menus[menuName];
        if (byMonitor?.[monitorName] !== menu)
            return;

        const nextByMonitor = Object.assign({}, byMonitor);
        delete nextByMonitor[monitorName];

        const next = Object.assign({}, menus);
        if (Object.keys(nextByMonitor).length === 0)
            delete next[menuName];
        else
            next[menuName] = nextByMonitor;
        menus = next;
    }

    function menuForScreen(menuName, monitorName) {
        return menus[menuName]?.[monitorName] ?? null;
    }

    function maxMenuBottomForScreen(monitorName) {
        let bottom = 0;
        for (const byMonitor of Object.values(menus)) {
            const menu = byMonitor[monitorName];
            if (menu)
                bottom = Math.max(bottom, menu.panelBottom);
        }

        return bottom;
    }
}
