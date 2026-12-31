import QtQuick
import Seaglass

/// Which part of the output is shown. It can be dragged.
Item {
    id: bar

    required property TerminalView view
    readonly property int shown: view.rowsShown
    readonly property int most: Math.max(0, view.rowsTotal - shown)
    readonly property real room: height - thumb.height

    /// Shows the part that has its middle at a height.
    function goTo(middle: real) {
        view.scrollTo(Math.round((middle - thumb.height / 2) / Math.max(1, room) * most));
    }

    objectName: "scrollBar"
    visible: most > 0 && height > 60
    width: 14

    Rectangle {
        id: thumb

        objectName: "scrollThumb"
        anchors.horizontalCenter: parent.horizontalCenter
        y: bar.most > 0 ? bar.room * Math.min(1, bar.view.rowsAbove / bar.most) : 0
        width: area.containsMouse || area.pressed ? 8 : 4
        height: Math.max(32, bar.height * bar.shown / Math.max(1, bar.view.rowsTotal))
        radius: width / 2
        color: Look.dim
        opacity: area.pressed ? 0.9 : area.containsMouse ? 0.7 : 0.4

        Behavior on width {
            enabled: Look.moves

            NumberAnimation {
                duration: 110
                easing.type: Easing.OutCubic
            }
        }
        Behavior on opacity {
            enabled: Look.moves

            NumberAnimation {
                duration: 110
            }
        }
    }
    Repeater {
        model: bar.view.failed
        delegate: Rectangle {
            required property var modelData

            objectName: "failedPlace"
            anchors.horizontalCenter: parent.horizontalCenter
            y: Math.min(bar.height - height, modelData.row / Math.max(1, bar.view.rowsTotal) * bar.height)
            width: 8
            height: 3
            radius: 1.5
            color: Look.failed
        }
    }
    MouseArea {
        id: area

        /// Where in the thumb it is held.
        property real held: 0

        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.ArrowCursor
        preventStealing: true
        onPressed: mouse => {
            const inside = mouse.y >= thumb.y && mouse.y < thumb.y + thumb.height;
            held = inside ? mouse.y - thumb.y - thumb.height / 2 : 0;
            if (!inside)
                bar.goTo(mouse.y);
        }
        onPositionChanged: mouse => {
            if (pressed)
                bar.goTo(mouse.y - held);
        }
    }
}
