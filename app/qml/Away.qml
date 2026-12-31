import QtQuick
import Seaglass

/// What happened in a session while the person was away. It goes when they begin to
/// work there, or press it away.
Rectangle {
    id: away

    required property Workspace workspace
    required property int session
    /// Something happened there.
    required property bool wanted

    signal readingWanted
    signal changesWanted

    function dismiss() {
        if (wanted)
            workspace.forgetAway(session);
    }

    objectName: "away"
    visible: wanted && recent.event !== ""
    height: words.y + words.height + (said.visible ? said.height + 8 : 0) + 12
    radius: Look.page
    color: Look.notice
    border.color: Look.rim
    Accessible.role: Accessible.AlertMessage
    Accessible.name: [head.text, what.text, files.visible ? files.text : "", commands.visible ? commands.text : "", said.text].filter(part => part !== "").join(". ")

    onWantedChanged: {
        if (wanted)
            recent.tell(session);
        else
            recent.forget();
    }
    Component.onCompleted: if (wanted)
        recent.tell(session)

    Recent {
        id: recent

        workspace: away.workspace
    }
    // The text below hears nothing of it.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onWheel: wheel => wheel.accepted = false
    }
    Column {
        id: words

        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.right: buttons.left
        anchors.rightMargin: 12
        y: 12
        spacing: 4

        Text {
            id: head

            objectName: "awayHead"
            width: parent.width
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            font.pixelSize: 14
            text: qsTr("While you were away for %1").arg(recent.away)
        }
        Item {
            width: parent.width
            height: what.height

            Text {
                id: what

                objectName: "awayEvent"
                anchors.left: parent.left
                width: Math.min(implicitWidth, parent.width)
                elide: Text.ElideRight
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignLeft
                color: recent.asks ? Look.waits : recent.failed ? Look.failed : Look.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
                text: recent.event
            }
            Row {
                id: facts

                anchors.left: what.right
                anchors.leftMargin: 24
                anchors.verticalCenter: what.verticalCenter
                spacing: 20
                visible: what.width + width + 24 <= parent.width

                Text {
                    id: files

                    objectName: "awayFiles"
                    visible: recent.files > 0
                    color: Look.dim
                    font.pixelSize: 14
                    text: qsTr("Files changed: %1").arg(recent.files)
                }
                Text {
                    id: commands

                    objectName: "awayCommands"
                    visible: recent.commands > 0
                    color: Look.dim
                    font.pixelSize: 14
                    text: qsTr("Commands run: %1").arg(recent.commands)
                }
            }
        }
    }
    // Below the buttons, so that it has all of the width for itself.
    Text {
        id: said

        objectName: "awaySaid"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 16
        y: words.y + words.height + 8
        visible: text !== ""
        maximumLineCount: 2
        wrapMode: Text.Wrap
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: Look.text
        font.pixelSize: 15
        // Its last paragraph has the result or the question.
        text: recent.said.split("\n").pop()
    }
    Row {
        id: buttons

        anchors.right: parent.right
        anchors.rightMargin: 8
        y: 8
        spacing: 6

        Choice {
            objectName: "awayChanges"
            anchors.verticalCenter: parent.verticalCenter
            visible: recent.files > 0 && away.width > 560
            implicitHeight: 30
            focusPolicy: Qt.NoFocus
            text: qsTr("Show the changes")
            onClicked: away.changesWanted()
        }
        Choice {
            objectName: "awayRead"
            anchors.verticalCenter: parent.verticalCenter
            visible: recent.claude && recent.said !== "" && away.width > 420
            implicitHeight: 30
            focusPolicy: Qt.NoFocus
            text: qsTr("Read the reply")
            onClicked: away.readingWanted()
        }
        IconButton {
            objectName: "awayClose"
            anchors.verticalCenter: parent.verticalCenter
            implicitWidth: 30
            implicitHeight: 30
            sign: "M3 3l8 8M11 3l-8 8"
            text: qsTr("Close")
            onClicked: away.dismiss()
        }
    }
}
