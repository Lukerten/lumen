pragma Singleton

import QtQuick

QtObject {
    id: root

    property var active: null

    function claim(menu) {
        if (root.active !== null && root.active !== menu)
            root.active.close();
        root.active = menu;
    }

    function release(menu) {
        if (root.active === menu)
            root.active = null;
    }
}
