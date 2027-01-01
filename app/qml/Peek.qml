import QtQuick
import Seaglass

/// What a session is about, beside its row while the mouse rests there: its whole
/// name, how it stands, and what was said or printed last.
Rectangle {
    id: peek

    required property Workspace workspace
    property int session: 0
    property string title
    property string word
    property int state_: 0
    property string since
    /// See `CallCount`.
    property var calls: []

    /// Shows a session. One that is in sight has nothing more to say than its name.
    function about(which: int, inSight: bool) {
        if (which === session)
            return;
        session = which;
        if (inSight)
            recent.forget();
        else
            recent.look(which);
    }
    function forget() {
        session = 0;
        recent.forget();
    }

    component Said: Column {
        id: part

        required property string by
        required property string words
        property int most: 3

        width: parent.width
        visible: words !== ""
        spacing: 2

        Text {
            width: parent.width
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            font.pixelSize: 14
            text: part.by
        }
        Text {
            objectName: "peekWords"
            width: parent.width
            wrapMode: Text.Wrap
            maximumLineCount: part.most
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 15
            text: part.words
        }
    }

    objectName: "peek"
    visible: session > 0
    width: 380
    height: all.height + 28
    radius: Look.page
    color: Look.notice
    border.color: Look.rim
    onVisibleChanged: if (visible && Look.moves)
        appear.restart()

    NumberAnimation {
        id: appear

        target: peek
        property: "opacity"
        from: 0
        to: 1
        duration: 110
    }

    Recent {
        id: recent

        workspace: peek.workspace
    }
    Column {
        id: all

        x: 16
        y: 14
        width: parent.width - 32
        spacing: 12

        Column {
            width: parent.width
            spacing: 2

            Text {
                objectName: "peekTitle"
                width: parent.width
                wrapMode: Text.Wrap
                maximumLineCount: 3
                elide: Text.ElideRight
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignLeft
                color: Look.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
                text: peek.title
            }
            Row {
                visible: peek.word !== ""
                spacing: 10

                Text {
                    objectName: "peekWord"
                    color: Look.ofState(peek.state_, false)
                    font.pixelSize: 14
                    text: peek.word
                }
                Text {
                    visible: text !== ""
                    color: Look.dim
                    font.pixelSize: 14
                    text: peek.since
                }
            }
        }
        Column {
            width: parent.width
            visible: peek.calls.length > 0
            spacing: 4

            Repeater {
                model: peek.calls
                delegate: Row {
                    id: one

                    required property var modelData

                    spacing: 8

                    AssistantIcon {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 14
                        height: 14
                        assistant: one.modelData.assistant
                        rests: one.modelData.running === 0
                    }
                    Text {
                        objectName: "peekCalls"
                        color: Look.text
                        font.pixelSize: 14
                        text: one.modelData.words
                    }
                }
            }
        }
        Said {
            by: qsTr("You")
            words: recent.asked
        }
        Said {
            by: "Claude"
            words: recent.said
            most: 8
        }
        Column {
            objectName: "peekLines"
            width: parent.width
            visible: recent.lines.length > 0

            Repeater {
                model: recent.lines
                delegate: Text {
                    required property string modelData

                    width: parent?.width ?? 0
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    font.family: peek.workspace.latinFont
                    font.pixelSize: 14
                    color: Look.text
                    text: modelData
                }
            }
        }
    }
}
