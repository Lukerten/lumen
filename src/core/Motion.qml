pragma Singleton

import QtQuick

QtObject {
    readonly property int duration: Config.barSpeed
    readonly property int easing: Easing.InOutCubic
}
