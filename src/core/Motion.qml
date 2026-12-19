pragma Singleton

import QtQuick

QtObject {
    readonly property int duration: Config.reduceMotion ? 0 : Config.barSpeed
    readonly property int colorDuration: Math.min(Config.barSpeed, 120)
    readonly property int easing: Easing.OutCubic
}
