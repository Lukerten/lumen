pragma Singleton

import QtQuick

QtObject {
    property var activePopup: null

    function claim(popup) {
        if (activePopup !== null && activePopup !== popup)
            activePopup.close();

        activePopup = popup;
    }

    function release(popup) {
        if (activePopup === popup)
            activePopup = null;
    }
}
