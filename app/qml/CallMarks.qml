import QtQuick
import Seaglass

/// The marks of the AIs that were called, each with the number of calls. A mark is
/// in colour while one of its calls runs.
Row {
    id: marks

    /// See `CallCount`.
    required property var calls
    property color ink: Look.dim
    /// The marks alone.
    property bool numbers: true
    property real size: 14

    /// All of it for those who can't see it.
    readonly property string inWords: calls.map(count => count.words).join("\n")

    spacing: 8

    Repeater {
        model: marks.calls
        delegate: Row {
            id: mark

            required property var modelData

            objectName: "callMark"
            height: marks.size
            spacing: 4

            AssistantIcon {
                objectName: "callMarkIcon"
                width: marks.size
                height: marks.size
                assistant: mark.modelData.assistant
                rests: mark.modelData.running === 0
            }
            Text {
                objectName: "callMarkNumber"
                anchors.verticalCenter: parent.verticalCenter
                visible: marks.numbers
                color: marks.ink
                font.pixelSize: 14
                text: mark.modelData.all
            }
        }
    }
}
