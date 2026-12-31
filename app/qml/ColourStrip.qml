import QtQuick
import Seaglass

/// A few colours on their ground, as a session with them would look.
Rectangle {
    id: strip

    /// Those of the text first.
    required property var inks

    property alias ground: strip.color

    visible: inks.length > 0
    width: 52
    height: 22
    radius: 4
    border.color: Look.rim

    Row {
        anchors.centerIn: parent
        spacing: 4

        Repeater {
            model: strip.inks
            delegate: Rectangle {
                required property var modelData

                width: 6
                height: 10
                radius: 2
                color: modelData
            }
        }
    }
}
