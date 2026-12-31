pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// Everything the person asked in the conversation, beside its text. A press opens
/// the reply to it in the reading page.
FocusScope {
    id: panel

    required property Workspace workspace
    required property int session
    /// Claude works. After that there may be a new message.
    required property int state_
    readonly property bool hasKeyboard: visible && activeFocus

    signal placeWanted(real place)
    /// It is gone, and the keyboard is free.
    signal closed

    function toggle() {
        if (visible)
            close();
        else
            open();
    }
    function open() {
        visible = true;
        list.currentIndex = 0;
        recent.list(session);
        list.forceActiveFocus();
        if (Look.moves)
            comes.restart();
    }
    function close() {
        const had = activeFocus;
        visible = false;
        recent.forget();
        if (had)
            closed();
    }

    objectName: "messages"
    visible: false
    onState_Changed: if (visible)
        recent.list(session)

    Recent {
        id: recent

        workspace: panel.workspace
    }
    NumberAnimation {
        id: comes

        target: shift
        property: "x"
        from: (Application.layoutDirection === Qt.RightToLeft ? -1 : 1) * 40
        to: 0
        duration: 170
        easing.type: Easing.OutCubic
    }
    NumberAnimation {
        target: ground
        property: "opacity"
        running: comes.running
        from: 0.3
        to: 1
        duration: 170
    }
    Rectangle {
        id: ground

        anchors.fill: parent
        radius: Look.page
        color: Look.notice
        border.color: list.activeFocus ? Look.focus : Look.rim
        transform: Translate {
            id: shift
        }
        Accessible.role: Accessible.Pane
        Accessible.name: heading.text

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.ArrowCursor
            acceptedButtons: Qt.AllButtons
            onPressed: list.forceActiveFocus()
            onWheel: wheel => wheel.accepted = true
        }
        Text {
            id: heading

            anchors.left: parent.left
            anchors.leftMargin: 16
            anchors.right: closer.left
            anchors.rightMargin: 8
            height: 44
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
            color: Look.dim
            font.pixelSize: 14
            text: qsTr("Your messages in this conversation")
        }
        IconButton {
            id: closer

            objectName: "closeMessages"
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: heading.verticalCenter
            implicitWidth: 28
            implicitHeight: 28
            sign: "M3 3l8 8M11 3l-8 8"
            text: qsTr("Close the list")
            onClicked: panel.close()
        }
        ListView {
            id: list

            objectName: "messagesList"
            anchors.fill: parent
            anchors.topMargin: heading.height
            anchors.bottomMargin: 8
            focus: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            // The mouse presses, it does not drag.
            acceptedButtons: Qt.NoButton
            highlightMoveDuration: Look.moves ? 110 : 0
            highlightResizeDuration: 0
            model: recent.messages
            onModelChanged: currentIndex = count > 0 ? 0 : -1
            Accessible.role: Accessible.List
            Accessible.name: heading.text
            Keys.onEscapePressed: panel.close()
            Keys.onReturnPressed: event => {
                if (!event.isAutoRepeat && currentIndex >= 0)
                    panel.placeWanted(recent.messages[currentIndex].place);
            }
            Keys.onEnterPressed: event => {
                if (!event.isAutoRepeat && currentIndex >= 0)
                    panel.placeWanted(recent.messages[currentIndex].place);
            }
            delegate: Item {
                id: row

                required property int index
                required property var modelData

                objectName: "message"
                width: ListView.view.width
                height: said.height + 16
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.when + ", " + modelData.text
                Accessible.onPressAction: panel.placeWanted(modelData.place)

                Ground {
                    anchors.fill: parent
                    anchors.leftMargin: 8
                    anchors.rightMargin: 8
                    over: overRow.hovered
                    rest: list.activeFocus && row.ListView.isCurrentItem ? 1 : 0
                    ink: Look.button
                }
                Text {
                    id: when

                    anchors.left: parent.left
                    anchors.leftMargin: 16
                    y: 9
                    width: 62
                    horizontalAlignment: Text.AlignLeft
                    elide: Text.ElideRight
                    color: Look.dim
                    font.pixelSize: 14
                    text: row.modelData.when
                }
                Text {
                    id: said

                    objectName: "messageText"
                    anchors.left: when.right
                    anchors.leftMargin: 8
                    anchors.right: parent.right
                    anchors.rightMargin: 18
                    y: 8
                    wrapMode: Text.Wrap
                    maximumLineCount: 2
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    color: Look.text
                    font.pixelSize: 15
                    text: row.modelData.text
                }
                Hand {
                    id: overRow
                }
                TapHandler {
                    onTapped: {
                        list.currentIndex = row.index;
                        panel.placeWanted(row.modelData.place);
                    }
                }
            }
            Text {
                objectName: "nothingAsked"
                x: 16
                y: 4
                width: parent.width - 32
                visible: list.count === 0 && recent.known
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.dim
                font.pixelSize: 15
                text: qsTr("Nothing was asked here yet.")
            }
        }
    }
}
