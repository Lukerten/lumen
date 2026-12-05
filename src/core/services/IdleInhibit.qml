pragma Singleton

import QtQuick

QtObject {
    id: root

    // Shared by every bar window, which each attach their own inhibitor to this state.
    property bool inhibited: false

    function toggle(): void {
        root.inhibited = !root.inhibited;
    }
}
