pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// The commands of a session with their output folded away, and the lines that
/// have the words somebody looks for.
Rectangle {
    id: page

    required property TerminalView view
    readonly property bool hasKeyboard: field.activeFocus

    function open() {
        if (visible) {
            close();
            return;
        }
        visible = true;
        field.text = "";
        outline.open = true;
        field.forceActiveFocus();
    }
    function takeFocus() {
        field.forceActiveFocus();
    }
    function close() {
        if (!visible)
            return;
        visible = false;
        outline.open = false;
        view.forceActiveFocus();
    }

    objectName: "foldedOutput"
    visible: false
    radius: Look.page
    color: Look.notice
    border.color: hasKeyboard ? Look.focus : Look.edge

    Outline {
        id: outline

        objectName: "outline"
        view: page.view
        accent: Look.focus
        onGone: page.close()
        onCurrentChanged: Qt.callLater(() => list.positionViewAtIndex(current, ListView.Contain))
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onPressed: field.forceActiveFocus()
        onWheel: wheel => wheel.accepted = true
    }
    Item {
        id: top

        width: parent.width
        height: 46

        TextInput {
            id: field

            objectName: "foldWanted"
            anchors.left: parent.left
            anchors.leftMargin: 16
            anchors.right: done.left
            anchors.rightMargin: 10
            height: parent.height
            verticalAlignment: TextInput.AlignVCenter
            clip: true
            selectByMouse: true
            maximumLength: 300
            color: Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            Accessible.name: hint.text
            onTextChanged: outline.wanted = text
            Keys.onPressed: event => {
                const back = Application.layoutDirection === Qt.RightToLeft ? Qt.Key_Right : Qt.Key_Left;
                switch (event.key) {
                case Qt.Key_Escape:
                    page.close();
                    break;
                case Qt.Key_Up:
                    outline.current--;
                    break;
                case Qt.Key_Down:
                    outline.current++;
                    break;
                case Qt.Key_PageUp:
                    outline.current -= 10;
                    break;
                case Qt.Key_PageDown:
                    outline.current += 10;
                    break;
                case Qt.Key_Left:
                case Qt.Key_Right:
                    // In the words it moves the cursor.
                    if (field.text !== "")
                        return;
                    outline.fold(outline.current, event.key === back);
                    break;
                case Qt.Key_Return:
                case Qt.Key_Enter:
                    if (event.modifiers & Qt.ControlModifier)
                        outline.go(outline.current);
                    else
                        outline.turn(outline.current);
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
            text: qsTr("Show only the lines with these words")
        }
        IconButton {
            id: done

            objectName: "foldClose"
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            sign: "M3 3l8 8M11 3l-8 8"
            text: qsTr("Close the list")
            onClicked: page.close()
        }
        Rectangle {
            anchors.bottom: parent.bottom
            width: parent.width
            height: 1
            color: Look.button
        }
    }
    Text {
        objectName: "foldNothing"
        anchors.centerIn: parent
        width: parent.width - 48
        visible: outline.ready && outline.count === 0
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.Wrap
        color: Look.dim
        text: field.text === "" ? qsTr("No command has run here yet.") : qsTr("No line has these words.")
    }
    ListView {
        id: list

        objectName: "foldList"
        anchors.fill: parent
        anchors.topMargin: top.height + 6
        anchors.bottomMargin: 6
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: outline
        delegate: Item {
            id: row

            required property int index
            required property bool isCommand
            required property string words
            required property string plain
            required property bool folded
            required property int many
            required property bool failed
            required property bool fromRight

            objectName: isCommand ? "foldCommand" : "foldLine"
            width: list.width
            height: Math.max(isCommand ? 36 : 24, line.implicitHeight + (isCommand ? 12 : 4))
            Accessible.role: Accessible.ListItem
            Accessible.name: isCommand ? plain + ", " + how.words : plain
            Accessible.selected: index === outline.current

            Rectangle {
                anchors.fill: parent
                anchors.leftMargin: 6
                anchors.rightMargin: 6
                radius: Look.control
                color: Look.button
                visible: row.index === outline.current || over.hovered
                border.color: row.index === outline.current ? Look.focus : "transparent"
            }
            FoldSign {
                id: sign

                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                visible: row.isCommand && row.many > 0
                open: !row.folded
                fromRight: Application.layoutDirection === Qt.RightToLeft
            }
            Text {
                id: line

                anchors.left: sign.right
                anchors.leftMargin: row.isCommand ? 10 : 20
                anchors.right: how.left
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                LayoutMirroring.enabled: false
                horizontalAlignment: row.fromRight ? Text.AlignRight : Text.AlignLeft
                textFormat: Text.StyledText
                wrapMode: row.isCommand ? Text.NoWrap : Text.Wrap
                elide: row.isCommand ? Text.ElideRight : Text.ElideNone
                font: page.view.letters
                color: row.isCommand ? Look.text : Look.dim
                text: row.isCommand && row.plain === "" ? qsTr("Without a command") : row.words
            }
            Row {
                id: how

                readonly property string words: (row.failed ? failed.text + ", " : "") + many.text

                anchors.right: parent.right
                anchors.rightMargin: 16
                anchors.verticalCenter: parent.verticalCenter
                width: row.isCommand ? implicitWidth : 0
                visible: row.isCommand
                spacing: 14

                Text {
                    id: failed

                    visible: row.failed
                    color: Look.failed
                    font.pixelSize: 15
                    text: qsTr("Failed")
                }
                Text {
                    id: many

                    color: Look.dim
                    font.pixelSize: 15
                    text: qsTr("Lines: %1").arg(row.many)
                }
            }
            HoverHandler {
                id: over
            }
            TapHandler {
                onTapped: {
                    outline.current = row.index;
                    outline.turn(row.index);
                }
            }
        }
    }
}
