pragma Singleton

import QtQuick

QtObject {
    id: root

    property var activePopup: null
    property var pendingActivation: null

    function claim(popup, activation) {
        if (root.activePopup === popup) {
            root.pendingActivation = null;
            return true;
        }

        if (root.activePopup !== null) {
            root.pendingActivation = activation;
            root.activePopup.close();
            return false;
        }

        root.activePopup = popup;
        return true;
    }

    function release(popup) {
        if (root.activePopup !== popup)
            return;

        root.activePopup = null;
        const activation = root.pendingActivation;
        root.pendingActivation = null;
        if (activation)
            activation();
    }
}
