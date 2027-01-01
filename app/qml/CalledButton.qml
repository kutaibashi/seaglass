import QtQuick
import QtQuick.Templates as T
import Seaglass

/// Whom a chat in the sidebar called, and how often. A press opens the calls.
T.Button {
    id: button

    /// See `CallCount`.
    required property var calls

    objectName: "rowCalls"
    visible: calls.length > 0
    width: visible ? marks.width + 8 : 0
    height: 20
    focusPolicy: Qt.NoFocus
    Accessible.name: qsTr("Show the calls") + ", " + marks.inWords
    background: Ground {
        over: button.hovered
        down: button.pressed
        ink: Look.mark(1)
        light: 0.5
        deep: 0.8
    }
    contentItem: Item {
        CallMarks {
            id: marks

            anchors.centerIn: parent
            calls: button.calls
            ink: button.hovered ? Look.text : Look.sideDim
        }
    }

    Hand {}
}
