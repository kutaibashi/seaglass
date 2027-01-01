import QtQuick
import Seaglass

/// One call: who was asked what, how long it took, how it stands, and below that
/// what it does now or what it answered.
Item {
    id: row

    required property callLine line
    /// The keyboard is on it.
    property bool current: false
    readonly property string stands: line.state_ === Workspace.State.Working ? qsTr("works") : line.state_ === Workspace.State.Failed ? qsTr("no answer") : qsTr("done")

    signal pressed

    objectName: "callRow"
    implicitHeight: 56
    Accessible.role: Accessible.Button
    Accessible.name: [line.name, line.title, stands, line.time, line.text].filter(part => part !== "").join(", ")
    Accessible.onPressAction: pressed()

    Ground {
        id: ground

        anchors.fill: parent
        over: over.hovered
        rest: row.current ? 1 : 0
        ink: Look.button
        border.width: row.activeFocus ? 2 : 0
        border.color: Look.focus
    }
    AssistantIcon {
        id: icon

        objectName: "callIcon"
        anchors.left: parent.left
        anchors.leftMargin: 10
        y: 9
        width: 18
        height: 18
        assistant: row.line.assistant
        rests: row.line.state_ !== Workspace.State.Working
    }
    Text {
        id: title

        objectName: "callTitle"
        anchors.left: icon.right
        anchors.leftMargin: 10
        anchors.right: time.left
        anchors.rightMargin: 12
        y: 7
        elide: Text.ElideRight
        maximumLineCount: 1
        horizontalAlignment: Text.AlignLeft
        textFormat: Text.PlainText
        color: Look.text
        font.pixelSize: 15
        font.weight: Font.Medium
        text: row.line.title
    }
    Text {
        id: time

        objectName: "callTime"
        anchors.right: sign.left
        anchors.rightMargin: 10
        anchors.baseline: title.baseline
        textFormat: Text.PlainText
        color: below.color
        font.pixelSize: 14
        text: row.line.time
    }
    Item {
        id: sign

        anchors.right: parent.right
        anchors.rightMargin: 10
        y: 10
        width: 15
        height: 15

        StateSign {
            objectName: "callSign"
            anchors.centerIn: parent
            scale: 15 / width
            state_: row.line.state_
            colour: Look.ofState(row.line.state_, false)
        }
    }
    Text {
        id: below

        objectName: "callText"
        anchors.left: title.left
        anchors.right: parent.right
        anchors.rightMargin: 10
        y: 30
        elide: Text.ElideRight
        maximumLineCount: 1
        horizontalAlignment: Text.AlignLeft
        textFormat: Text.PlainText
        // On the ground it would be too little.
        color: Look.mix(Look.dim, Look.text, ground.share)
        font.pixelSize: 14
        text: row.line.text
    }
    Hand {
        id: over
    }
    TapHandler {
        onTapped: row.pressed()
    }
}
