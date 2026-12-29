import QtQuick
import Seaglass
import org.kde.layershell as Edge

/// The window at the upper edge of the screen, over all others. It hides when
/// the person goes on elsewhere.
OwnWindow {
    id: drop

    property bool wasActive: false

    drops: true
    width: Math.min(1500, Math.round(Screen.width * 0.8))
    height: Math.round(Screen.height * 0.5)
    onActiveChanged: {
        if (wasActive && !active)
            leaves.start();
        else if (active)
            leaves.stop();
        wasActive = active;
    }

    Edge.Window.scope: "seaglass-drop"
    Edge.Window.layer: Edge.Window.LayerTop
    Edge.Window.anchors: Edge.Window.AnchorTop
    Edge.Window.exclusionZone: 0
    Edge.Window.keyboardInteractivity: Edge.Window.KeyboardInteractivityOnDemand
    Edge.Window.wantsToBeOnActiveScreen: true

    // A menu of ours takes the keyboard only for a moment.
    Timer {
        id: leaves

        interval: 150
        onTriggered: drop.visible = false
    }
}
