import QtQuick
import Seaglass

/// The window at the upper edge of the screen, over all others. It hides when
/// the person goes on elsewhere.
OwnWindow {
    id: drop

    property bool wasActive: false

    drops: true
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    width: Math.min(1500, Math.round(Screen.width * 0.8))
    height: Math.round(Screen.height * 0.5)
    x: Screen.virtualX + Math.round((Screen.width - width) / 2)
    y: Screen.virtualY
    onActiveChanged: {
        if (wasActive && !active)
            leaves.start();
        else if (active)
            leaves.stop();
        wasActive = active;
    }

    // A menu of ours takes the keyboard only for a moment.
    Timer {
        id: leaves

        interval: 150
        onTriggered: drop.visible = false
    }
}
