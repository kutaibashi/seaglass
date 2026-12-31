pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// Finds anything there is, and goes there or does it.
Item {
    id: palette

    required property Workspace workspace

    /// Everything is done, and the keyboard is free.
    signal closed
    /// An action of the window was chosen.
    signal asked(int act)
    /// A saved command has blanks, a command is to be saved, a saved message is
    /// wanted.
    signal blanksAsked(string line)
    signal keepingAsked(string line)
    signal messageAsked(string words)
    /// A conversation was chosen to be read.
    signal readingAsked(int session, string account, string conversation, string folder)

    function open(placesOnly: bool, talksOnly = false) {
        if (visible && library.placesOnly === placesOnly && library.talksOnly === talksOnly) {
            close();
            return;
        }
        library.placesOnly = placesOnly;
        library.talksOnly = talksOnly;
        // First, so that what searches below it has stopped.
        visible = true;
        library.open = true;
        field.text = "";
        field.forceActiveFocus();
        if (workspace.animates())
            appear.restart();
    }
    /// Opens it with something to look for.
    function look(words: string) {
        if (!visible)
            open(false);
        field.text = words;
    }
    function close() {
        if (!visible)
            return;
        library.open = false;
        visible = false;
        closed();
    }
    function nameOf(group: int): string {
        switch (group) {
        case Library.Group.Tasks:
            return qsTr("What do you want to do?");
        case Library.Group.Places:
            return qsTr("Sessions and projects");
        case Library.Group.Actions:
            return qsTr("Actions");
        case Library.Group.Saved:
            return qsTr("Saved");
        case Library.Group.Talks:
            return qsTr("Conversations with Claude");
        default:
            return qsTr("Commands from before");
        }
    }

    objectName: "palette"
    visible: false

    Library {
        id: library

        workspace: palette.workspace
        accent: Look.focus
        onAsked: act => palette.asked(act)
        onBlanksAsked: line => palette.blanksAsked(line)
        onKeepingAsked: line => palette.keepingAsked(line)
        onMessageAsked: words => palette.messageAsked(words)
        onDone: palette.close()
        onReadingAsked: (session, account, conversation, folder) => palette.readingAsked(session, account, conversation, folder)
        onCurrentChanged: Qt.callLater(list.reveal)
    }
    // A press beside it closes it and does nothing else.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onPressed: palette.close()
        onWheel: wheel => wheel.accepted = true
    }
    Rectangle {
        id: card

        objectName: "paletteCard"
        anchors.horizontalCenter: parent.horizontalCenter
        y: Look.gap
        width: Math.min(parent.width - 2 * Look.gap, 760)
        height: Math.min(parent.height - 2 * Look.gap, content.height + 2)
        radius: Look.page
        // It lies over text, which must not shine through.
        color: Look.notice
        border.color: Look.rim

        ParallelAnimation {
            id: appear

            NumberAnimation {
                target: card
                property: "opacity"
                from: 0
                to: 1
                duration: 110
            }
            NumberAnimation {
                target: card
                property: "scale"
                from: 0.98
                to: 1
                duration: 110
                easing.type: Easing.OutCubic
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.ArrowCursor
            acceptedButtons: Qt.AllButtons
        }
        Column {
            id: content

            x: 1
            y: 1
            width: parent.width - 2

            Item {
                width: parent.width
                height: 58

                TextInput {
                    id: field

                    objectName: "wanted"
                    anchors.fill: parent
                    anchors.leftMargin: 22
                    anchors.rightMargin: 22
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    selectByMouse: true
                    maximumLength: 300
                    color: Look.text
                    selectionColor: Look.focus
                    selectedTextColor: Look.inkOnFocus
                    font.pixelSize: 19
                    Accessible.name: hint.text
                    onTextChanged: library.wanted = text
                    Keys.onPressed: event => {
                        switch (event.key) {
                        case Qt.Key_Escape:
                            palette.close();
                            break;
                        case Qt.Key_Return:
                        case Qt.Key_Enter:
                            if (!event.isAutoRepeat)
                                library.take((event.modifiers & Qt.ControlModifier) !== 0);
                            break;
                        case Qt.Key_Delete:
                            if (!library.currentIsSaved || !(event.modifiers & Qt.ShiftModifier))
                                return;
                            library.forget();
                            break;
                        case Qt.Key_S:
                            if (!library.currentKeeps || event.modifiers !== Qt.ControlModifier)
                                return;
                            library.keep();
                            break;
                        case Qt.Key_Up:
                            library.step(-1);
                            break;
                        case Qt.Key_Down:
                            library.step(1);
                            break;
                        case Qt.Key_PageUp:
                            library.step(-2);
                            break;
                        case Qt.Key_PageDown:
                            library.step(2);
                            break;
                        case Qt.Key_Tab:
                        case Qt.Key_Backtab:
                            // With Ctrl it goes to another session.
                            if (event.modifiers & Qt.ControlModifier)
                                return;
                            break;
                        default:
                            return;
                        }
                        event.accepted = true;
                    }
                }
                Text {
                    id: hint

                    anchors.left: field.left
                    anchors.right: field.right
                    anchors.verticalCenter: parent.verticalCenter
                    visible: field.text === "" && field.preeditText === ""
                    elide: Text.ElideRight
                    color: Look.dim
                    font.pixelSize: 19
                    text: library.placesOnly ? qsTr("Go to a session or project") : qsTr("Search or run anything")
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: Look.button
                }
            }
            Flickable {
                id: list

                function reveal() {
                    const row = rows.itemAt(library.current);
                    if (!row)
                        return;
                    // The first one brings its heading along.
                    const top = library.current === 0 ? 0 : row.y;
                    if (top < contentY)
                        contentY = top;
                    else if (row.y + row.height > contentY + height)
                        contentY = row.y + row.height - height;
                }

                objectName: "foundList"
                width: parent.width
                height: Math.min(contentHeight, palette.height - 2 * Look.gap - 62 - foot.height)
                contentHeight: all.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                acceptedButtons: Qt.NoButton

                Column {
                    id: all

                    width: parent.width
                    topPadding: 8
                    bottomPadding: 8

                    Repeater {
                        id: rows

                        model: library
                        delegate: Item {
                            id: row

                            required property int index
                            required property int group
                            required property bool opens
                            required property string title
                            required property string line
                            required property string note
                            required property string place
                            required property string when
                            required property string keys
                            required property int state_
                            required property string assistant
                            required property bool isCode
                            readonly property bool isCurrent: index === library.current

                            objectName: "found"
                            width: all.width
                            height: (opens ? 32 : 0) + (line ? 64 : 38)
                            Accessible.role: Accessible.ListItem
                            Accessible.name: title.replace(/<[^>]*>/g, "")
                            Accessible.selected: isCurrent

                            Text {
                                visible: row.opens
                                x: 22
                                width: parent.width - 44
                                height: 32
                                verticalAlignment: Text.AlignVCenter
                                horizontalAlignment: Text.AlignLeft
                                color: Look.dim
                                font.pixelSize: 14
                                text: palette.nameOf(row.group)
                            }
                            Ground {
                                id: body

                                anchors.bottom: parent.bottom
                                x: 8
                                width: parent.width - 16
                                height: row.line ? 64 : 38
                                over: row.isCurrent
                                ink: Look.buttonHovered

                                Hand {
                                    // Only a mouse that moves chooses. One that
                                    // rests where a row appears does not.
                                    onPointChanged: if (hovered && list.mouse !== point.scenePosition) {
                                        if (list.mouse)
                                            library.current = row.index;
                                        list.mouse = point.scenePosition;
                                    }
                                }
                                TapHandler {
                                    onTapped: {
                                        library.current = row.index;
                                        library.take();
                                    }
                                }
                                AssistantIcon {
                                    id: sign

                                    objectName: "foundIcon"
                                    anchors.left: parent.left
                                    anchors.leftMargin: 14
                                    anchors.verticalCenter: name.verticalCenter
                                    width: 20
                                    height: 20
                                    visible: row.state_ >= 0
                                    assistant: row.assistant
                                }
                                Text {
                                    id: name

                                    objectName: "foundTitle"
                                    anchors.left: sign.visible ? sign.right : parent.left
                                    anchors.leftMargin: sign.visible ? 10 : 14
                                    y: row.line ? 6 : (parent.height - height) / 2
                                    width: Math.min(implicitWidth, facts.x > x ? facts.x - x - 20 : x - facts.x - facts.width - 20)
                                    elide: Text.ElideRight
                                    maximumLineCount: 1
                                    // Every letter that could act was made safe.
                                    textFormat: Text.StyledText
                                    color: Look.text
                                    font.family: row.isCode ? "IBM Plex Mono" : Application.font.family
                                    font.pixelSize: row.isCode ? 15 : 17
                                    text: row.title
                                }
                                Text {
                                    objectName: "foundLine"
                                    anchors.left: parent.left
                                    anchors.leftMargin: 14
                                    anchors.bottom: parent.bottom
                                    anchors.bottomMargin: 6
                                    width: Math.min(implicitWidth, parent.width - 28)
                                    visible: row.line !== ""
                                    elide: Text.ElideRight
                                    maximumLineCount: 1
                                    textFormat: Text.StyledText
                                    color: Look.dim
                                    font.pixelSize: 15
                                    text: row.line
                                }
                                // In columns: how it stands, where, and when.
                                Row {
                                    id: facts

                                    anchors.right: parent.right
                                    anchors.rightMargin: 14
                                    anchors.verticalCenter: name.verticalCenter
                                    spacing: 18

                                    component Fact: Text {
                                        visible: text !== ""
                                        elide: Text.ElideRight
                                        textFormat: Text.PlainText
                                        color: Look.dim
                                        font.pixelSize: 14
                                    }
                                    Fact {
                                        objectName: "foundKeys"
                                        text: row.keys ? palette.workspace.isolated(row.keys) : ""
                                    }
                                    Fact {
                                        objectName: "foundNote"
                                        color: Look.ofState(row.state_, false)
                                        text: row.note
                                    }
                                    Fact {
                                        objectName: "foundDetail"
                                        width: Math.min(implicitWidth, body.width * 0.3)
                                        text: row.place
                                    }
                                    Fact {
                                        objectName: "foundWhen"
                                        width: 78
                                        horizontalAlignment: Text.AlignRight
                                        text: row.when
                                    }
                                }
                            }
                        }
                    }
                }
                property var mouse: null
            }
            Text {
                id: foot

                objectName: visible && library.count === 0 && !library.learning ? "nothingFound" : "foot"
                visible: text !== ""
                height: visible ? 44 : 0
                width: parent.width
                leftPadding: 22
                rightPadding: 22
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignLeft
                elide: Text.ElideRight
                color: Look.dim
                font.pixelSize: 15
                text: library.learning ? qsTr("Older conversations are still being read.") : library.count === 0 ? qsTr("Nothing fits.") : library.currentReads ? qsTr("%1 only opens the conversation for reading.").arg(palette.workspace.isolated("Ctrl+Enter")) : library.currentIsSaved ? qsTr("%1 deletes it.").arg(palette.workspace.isolated("Shift+Delete")) : library.currentKeeps ? qsTr("%1 saves it to use again.").arg(palette.workspace.isolated("Ctrl+S")) : ""
            }
        }
    }
}
