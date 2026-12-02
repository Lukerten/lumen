import QtQuick
import Quickshell
import "theme"

ShellRoot {
  PanelWindow {
    anchors {
      top: true
      left: true
      right: true
    }
    implicitHeight: 32
    color: Colors.base00

    Text {
      anchors.centerIn: parent
      text: "lumen"
      color: Colors.base05
      font.pixelSize: 14
    }
  }
}
