pragma Singleton

import QtQuick

QtObject {
    id: root

    property bool inhibited: false

    function toggle(): void {
        root.inhibited = !root.inhibited;
    }
}
