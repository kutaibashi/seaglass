import QtQuick
import Seaglass

/// The gap between two sessions. Dragging it gives one of them more room.
Item {
    id: line

    /// It stands between left and right, not between up and down.
    required property bool upright

    /// Where the middle of the gap should be, on the stage.
    signal moved(real to)
    signal finished
    signal evened

    Rectangle {
        anchors.centerIn: parent
        width: line.upright ? 4 : Math.min(parent.width, 72)
        height: line.upright ? Math.min(parent.height, 72) : 4
        radius: 2
        color: Look.focus
        visible: opacity > 0
        opacity: near.share

        Fade {
            id: near

            to: area.containsMouse || area.pressed ? 1 : 0
        }
    }
    MouseArea {
        id: area

        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: line.upright ? Qt.SplitHCursor : Qt.SplitVCursor
        onPositionChanged: mouse => {
            if (!pressed)
                return;
            const at = mapToItem(line.parent, mouse.x, mouse.y);
            line.moved(line.upright ? at.x : at.y);
        }
        onReleased: line.finished()
        onDoubleClicked: line.evened()
    }
}
