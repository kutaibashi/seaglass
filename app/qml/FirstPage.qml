pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// What a person can begin with while no session is open: a new one, a
/// conversation from before, or a project.
Rectangle {
    id: first

    required property Workspace workspace
    /// Something lies over it that searches, too.
    property bool covered: false
    readonly property bool beside: width >= 900 && talkRows.any && projectRows.any
    readonly property string keys: workspace.keysOf(Workspace.Act.NewSession)

    /// The person types, which is a search here.
    signal typed(string words)
    signal projectWanted
    signal readingAsked(int session, string account, string conversation, string folder)

    /// Everything the keyboard reaches, in order.
    function stops(): var {
        return [begin, add, ...talkRows.stops(), ...projectRows.stops()];
    }
    function takeFocus() {
        begin.forceActiveFocus();
    }
    function step(places: int) {
        const all = stops();
        const at = all.findIndex(stop => stop.activeFocus);
        const next = all[(at + places + all.length) % all.length];
        next.forceActiveFocus();
        const top = next.mapToItem(content, 0, 0).y;
        page.contentY = Math.max(0, Math.min(page.contentHeight - page.height, Math.min(top - 20, Math.max(page.contentY, top + next.height + 20 - page.height))));
    }

    objectName: "empty"
    Keys.onDownPressed: step(1)
    Keys.onUpPressed: step(-1)
    Keys.onTabPressed: step(1)
    Keys.onBacktabPressed: step(-1)
    Keys.onPressed: event => {
        const letter = event.text;
        if (letter.trim() === "" || letter < " " || letter === "\x7f" || (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)))
            return;
        event.accepted = true;
        typed(letter);
    }

    Library {
        id: library

        workspace: first.workspace
        begins: true
        open: first.visible && !first.covered
        accent: Look.text
        onReadingAsked: (session, account, conversation, folder) => first.readingAsked(session, account, conversation, folder)
    }

    /// The rows of one kind below their heading.
    component Rows: Column {
        id: list

        required property int group
        required property string heading
        readonly property bool any: {
            for (let at = 0; at < all.count; ++at) {
                if ((all.itemAt(at) as Beginning)?.group === group)
                    return true;
            }
            return false;
        }

        function stops(): var {
            return Array.from({
                length: all.count
            }, (_, at) => all.itemAt(at)).filter(row => row.group === group);
        }

        visible: any

        Text {
            width: parent.width
            height: 34
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            font.pixelSize: 15
            text: list.heading
        }
        Repeater {
            id: all

            model: library
            delegate: Beginning {
                width: list.width
                visible: group === list.group
            }
        }
    }
    component Beginning: Item {
        id: row

        required property int index
        required property int group
        required property string title
        required property string place
        required property string when
        required property string folder
        readonly property bool isTalk: group === Library.Group.Talks

        function take(reads: bool) {
            library.current = index;
            library.take(reads);
        }

        objectName: isTalk ? "beginTalk" : "beginProject"
        height: 42
        Accessible.role: Accessible.Button
        Accessible.name: [title.replace(/<[^>]*>/g, ""), place, when].filter(part => part !== "").join(", ")
        Accessible.focusable: true
        Accessible.focused: activeFocus
        Accessible.onPressAction: take(false)
        Keys.onReturnPressed: event => take((event.modifiers & Qt.ControlModifier) !== 0)
        Keys.onEnterPressed: event => take((event.modifiers & Qt.ControlModifier) !== 0)
        Keys.onSpacePressed: take(false)

        Rectangle {
            anchors.fill: parent
            // The words stand below their heading.
            anchors.leftMargin: -12
            anchors.rightMargin: -12
            radius: Look.control
            color: over.hovered ? Look.button : "transparent"
            border.width: row.activeFocus ? 2 : 0
            border.color: Look.focus
        }
        Text {
            id: name

            objectName: "beginTitle"
            anchors.left: parent.left
            anchors.right: where.left
            anchors.rightMargin: 24
            anchors.verticalCenter: parent.verticalCenter
            elide: Text.ElideRight
            maximumLineCount: 1
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.StyledText
            color: Look.text
            text: row.title
        }
        Text {
            id: where

            anchors.right: time.left
            anchors.rightMargin: row.when === "" ? 0 : 24
            anchors.baseline: name.baseline
            width: Math.min(implicitWidth, parent.width * (row.isTalk ? 0.3 : 0.6))
            elide: row.isTalk ? Text.ElideRight : Text.ElideMiddle
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 15
            text: row.isTalk ? row.place : row.folder
        }
        Text {
            id: time

            anchors.right: parent.right
            anchors.baseline: name.baseline
            width: row.when === "" ? 0 : 84
            horizontalAlignment: Text.AlignRight
            color: Look.dim
            font.pixelSize: 15
            text: row.when
        }
        HoverHandler {
            id: over

            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            onTapped: row.take(false)
        }
    }

    // What is under it gets no press.
    MouseArea {
        anchors.fill: parent
        onPressed: first.takeFocus()
    }
    Flickable {
        id: page

        anchors.fill: parent
        anchors.margins: 1
        contentHeight: content.y + content.height + 32
        boundsBehavior: Flickable.StopAtBounds
        clip: true

        Column {
            id: content

            x: (page.width - width) / 2
            // A little above the middle, where one looks first.
            y: Math.max(32, Math.round((page.height - height) * 0.36))
            width: Math.min(page.width - 64, first.beside ? 980 : 620)
            spacing: 32

            Column {
                width: parent.width
                spacing: 6

                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignLeft
                    wrapMode: Text.Wrap
                    color: Look.text
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                    text: qsTr("No session is open")
                }
                Text {
                    width: parent.width
                    horizontalAlignment: Text.AlignLeft
                    wrapMode: Text.Wrap
                    color: Look.dim
                    font.pixelSize: 16
                    text: first.keys ? qsTr("Type to search, or press %1 for a new one.").arg(first.workspace.isolated(first.keys)) : qsTr("Type to search.")
                }
                Item {
                    width: 1
                    height: 10
                }
                Flow {
                    width: parent.width
                    spacing: 8

                    Choice {
                        id: begin

                        objectName: "firstSession"
                        activeFocusOnTab: false
                        strong: true
                        text: qsTr("New session")
                        onClicked: first.workspace.act(Workspace.Act.NewSession)
                    }
                    Choice {
                        id: add

                        objectName: "firstProject"
                        activeFocusOnTab: false
                        text: qsTr("Add a project")
                        onClicked: first.projectWanted()
                    }
                }
            }
            Grid {
                width: parent.width
                columns: first.beside ? 2 : 1
                columnSpacing: 64
                rowSpacing: 28

                Rows {
                    id: talkRows

                    width: first.beside ? Math.round((parent.width - parent.columnSpacing) * 0.58) : parent.width
                    group: Library.Group.Talks
                    heading: qsTr("Go on with a conversation")
                }
                Rows {
                    id: projectRows

                    width: first.beside ? parent.width - parent.columnSpacing - talkRows.width : parent.width
                    group: Library.Group.Places
                    heading: qsTr("Begin in a project")
                }
            }
        }
    }
}
