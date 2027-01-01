pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Seaglass

/// What changed in the files around a session, beside it.
Rectangle {
    id: panel

    required property Workspace workspace
    /// There is room for both. Without it, the panel lies over the session.
    required property bool beside
    required property bool blurred
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// The mark that makes a line start on the left.
    readonly property string fromLeft: String.fromCharCode(0x200e)
    /// The keyboard was here last, not in a session.
    property bool chosen: false
    readonly property bool hasKeyboard: list.activeFocus || since.activeFocus || noteText.activeFocus
    /// The lines that are chosen, as `ChangesModel` tells them.
    property var lines: ({})
    /// A note is written, about them or anew.
    property bool noting: false
    property int note: -1

    /// The keyboard is free.
    signal finished
    /// The person wants this in the message to Claude.
    signal messageWanted(int session, string words)

    /// Opens it, or gives it the keyboard, or closes it when it has that.
    function toggle() {
        if (visible && hasKeyboard) {
            close();
            return;
        }
        if (!visible)
            changes.openFor(workspace.focused);
        takeFocus();
    }
    function close() {
        if (!changes.open)
            return;
        keepNote();
        chosen = false;
        changes.close();
        finished();
    }
    function copy() {
        if (noteText.activeFocus)
            noteText.copy();
        else
            changes.copy(Math.min(list.from, list.currentIndex), Math.max(list.from, list.currentIndex));
    }
    /// The notes are in the message now.
    function forgetNotes() {
        chosen = false;
        changes.forgetNotes();
    }
    /// Opens the field for the lines that are chosen, or for a note.
    /// Before the first message, nobody knows yet who gets it.
    readonly property string noteHint: changes.talk.speaker !== "" ? qsTr("Note for %1").arg(changes.talk.speaker) : qsTr("Note for the AI")

    function write(which: int) {
        const about = lines;
        keepNote();
        if (which < 0 && (!changes.hasTalk || !about.path))
            return;
        note = which;
        lines = about;
        noting = true;
        noteText.text = which < 0 ? "" : list.currentItem?.line ?? "";
        side.begin();
        noteText.cursorPosition = noteText.length;
        noteText.forceActiveFocus();
        Qt.callLater(() => list.positionViewAtIndex(list.currentIndex, ListView.Contain));
    }
    /// Going away keeps what was written.
    function keepNote() {
        if (!noting)
            return;
        noting = false;
        if (note < 0)
            changes.addNote(lines, noteText.text);
        else
            changes.setNote(note, noteText.text);
        lines = ({});
    }
    function dropNote() {
        noteText.text = "";
        keepNote();
        list.forceActiveFocus();
    }
    function takeFocus() {
        chosen = true;
        list.forceActiveFocus();
    }

    objectName: "changes"
    // It belongs to its session and goes out of sight with it.
    visible: changes.open && (beside ? workspace.shown.indexOf(changes.host) >= 0 : workspace.focused === changes.host)
    radius: Look.page
    color: Look.glass(Look.session, Look.sessionSolid, blurred)
    border.color: hasKeyboard ? Look.focus : Look.edge
    onVisibleChanged: {
        if (visible && !beside)
            takeFocus();
        else if (!visible)
            keepNote();
    }
    // Nobody should type into a session that is covered.
    onBesideChanged: if (visible && !beside)
        takeFocus()
    Keys.onEscapePressed: close()

    Connections {
        function onDraftsWanted() {
            panel.keepNote();
        }
        function onEnding() {
            panel.keepNote();
        }

        target: panel.workspace
    }
    ChangesModel {
        id: changes

        workspace: panel.workspace
        watched: panel.visible
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onPressed: panel.takeFocus()
        onWheel: wheel => wheel.accepted = true
    }
    ColumnLayout {
        id: head

        LayoutMirroring.enabled: panel.fromRight
        LayoutMirroring.childrenInherit: true
        anchors.top: parent.top
        anchors.topMargin: 8
        anchors.left: parent.left
        anchors.leftMargin: 20
        anchors.right: parent.right
        anchors.rightMargin: 10
        spacing: 6

        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Text {
                Layout.alignment: Qt.AlignBaseline
                color: Look.text
                font.pixelSize: 15
                font.weight: Font.DemiBold
                text: qsTr("Changes")
            }
            Text {
                objectName: "changedFiles"
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignBaseline
                visible: changes.files > 0
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignLeft
                color: Look.dim
                font.pixelSize: 14
                text: qsTr("Files: %1").arg(changes.files) + (changes.cut ? " +" : "")
            }
            Item {
                Layout.fillWidth: true
                visible: changes.files === 0
            }
            Counts {
                objectName: "allCounts"
                Layout.alignment: Qt.AlignBaseline
                visible: changes.files > 0
                added: changes.added
                removed: changes.removed
            }
            IconButton {
                objectName: "closeChanges"
                sign: "M3 3l8 8M11 3l-8 8"
                text: qsTr("Close the changes")
                onClicked: panel.close()
            }
        }
        Picker {
            id: since

            objectName: "changesSince"
            // Without Claude, there is only one answer.
            visible: changes.hasTalk
            name: qsTr("Changes")
            choices: [
                {
                    value: ChangesModel.Since.Commit,
                    text: qsTr("Not committed")
                },
                {
                    value: ChangesModel.Since.Talk,
                    text: qsTr("This conversation")
                }
            ]
            value: changes.since
            onPicked: value => changes.since = value
        }
    }
    Rectangle {
        anchors.top: head.bottom
        anchors.topMargin: 6
        x: 1
        width: parent.width - 2
        height: 1
        color: Look.button
    }

    FontMetrics {
        id: metrics

        font: panel.workspace.codeFont
    }
    Text {
        // With the sign before it, whose font is higher than that of the code.
        id: oneLine

        visible: false
        font: panel.workspace.codeFont
        text: panel.fromLeft + "x"
    }
    // Below the list, so that what stands in its rows comes first.
    MouseArea {
        id: hand

        function rowAt(y: real): int {
            return list.indexAt(8, Math.max(0, Math.min(list.height - 1, y)) + list.contentY);
        }

        anchors.fill: list
        cursorShape: Qt.PointingHandCursor
        onPressed: mouse => {
            const row = rowAt(mouse.y);
            panel.takeFocus();
            if (row < 0)
                return;
            list.choose(row, mouse.modifiers & Qt.ShiftModifier);
        }
        onPositionChanged: mouse => {
            const row = rowAt(mouse.y);
            if (row >= 0 && panel.lines.path)
                list.choose(row, true);
        }
        onReleased: act()

        function act() {
            const kind = list.currentItem?.kind;
            if (panel.lines.path)
                panel.write(-1);
            else if (kind === ChangesModel.Kind.Note)
                panel.write(list.currentItem.number);
            else if (kind === ChangesModel.Kind.File)
                list.toggle(list.currentIndex);
        }
    }
    // Code is read from the left in every language.
    ListView {
        id: list

        readonly property real numbers: metrics.advanceWidth("0".repeat(Math.max(2, String(changes.highest).length))) + 8

        /// Where the choice of lines began.
        property int from: 0

        function choose(row: int, further: bool) {
            // What is written belongs to the lines before.
            if (panel.noting)
                panel.keepNote();
            currentIndex = row;
            if (!further)
                from = row;
            panel.lines = changes.lines(from, row);
        }
        function step(by: int, further: bool) {
            choose(Math.max(0, Math.min(count - 1, currentIndex + by)), further);
            positionViewAtIndex(currentIndex, ListView.Contain);
        }
        function toggle(row: int) {
            currentIndex = changes.toggle(row);
            from = currentIndex;
            panel.lines = ({});
            positionViewAtIndex(currentIndex, ListView.Contain);
        }

        objectName: "changesList"
        LayoutMirroring.enabled: false
        LayoutMirroring.childrenInherit: true
        anchors.top: head.bottom
        anchors.topMargin: 7
        anchors.bottom: below.top
        anchors.bottomMargin: 8
        x: 8
        width: parent.width - 16
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        highlightFollowsCurrentItem: false
        // A drag chooses lines. The wheel and the bar go through them.
        acceptedButtons: Qt.NoButton
        reuseItems: true
        model: changes
        Accessible.role: Accessible.List
        Accessible.name: qsTr("Changes")
        onActiveFocusChanged: if (activeFocus)
            panel.chosen = true
        Keys.onPressed: event => {
            const further = event.modifiers & Qt.ShiftModifier;
            if (event.matches(StandardKey.Copy))
                panel.copy();
            else if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))
                return;
            else if (event.key === Qt.Key_Up)
                step(-1, further);
            else if (event.key === Qt.Key_Down)
                step(1, further);
            else if (event.key === Qt.Key_PageUp)
                step(-Math.max(1, Math.floor(height / metrics.height) - 2), further);
            else if (event.key === Qt.Key_PageDown)
                step(Math.max(1, Math.floor(height / metrics.height) - 2), further);
            else if (event.key === Qt.Key_Home)
                step(-count, further);
            else if (event.key === Qt.Key_End)
                step(count, further);
            else if (event.key === Qt.Key_Space)
                toggle(currentIndex);
            else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
                hand.act();
            else if (event.key === Qt.Key_Delete && currentItem?.kind === ChangesModel.Kind.Note)
                changes.setNote(currentItem.number, "");
            else
                return;
            event.accepted = true;
        }

        delegate: Item {
            id: row

            required property int index
            required property int kind
            required property string path
            required property string line
            required property int number
            required property int added
            required property int removed
            required property bool isOpen
            required property var parts
            readonly property bool isFile: kind === ChangesModel.Kind.File
            readonly property bool isNote: kind === ChangesModel.Kind.Note
            readonly property bool isCurrent: ListView.isCurrentItem && list.activeFocus
            /// Room above a file, more where the lines of another end.
            readonly property int above: !isFile ? 0 : index === 0 ? 4 : 12
            readonly property bool isChosen: !isFile && !isNote && path === panel.lines.path && panel.lines.keys.includes(kind + ":" + number)

            objectName: isFile ? "changedFile" : isNote ? "changeNote" : "changedLine"
            width: list.width
            height: isFile ? above + 34 : isNote ? (written.item?.implicitHeight ?? 30) + 8 : kind === ChangesModel.Kind.Gap ? 20 : text.implicitHeight + 2
            Accessible.role: Accessible.ListItem
            Accessible.name: isFile ? path + (line ? ", " + line : "") + ", +" + added + " \u2212" + removed : line

            Rectangle {
                anchors.fill: parent
                anchors.topMargin: row.above
                radius: row.isFile ? Look.control : 0
                color: {
                    switch (row.kind) {
                    case ChangesModel.Kind.File:
                        return Look.mix(Look.button, Look.buttonHovered, near.share);
                    case ChangesModel.Kind.Added:
                        return Qt.alpha(Look.finished, 0.13);
                    case ChangesModel.Kind.Removed:
                        return Qt.alpha(Look.failed, 0.13);
                    }
                    return "transparent";
                }
                border.width: row.isCurrent ? 1 : 0
                border.color: Look.focus
            }
            Rectangle {
                anchors.fill: parent
                visible: row.isChosen
                color: Qt.alpha(Look.focus, 0.28)
            }
            Fade {
                id: near

                to: over.hovered ? 1 : 0
            }
            Hand {
                id: over
            }
            Loader {
                id: written

                active: row.isNote
                x: list.numbers + 8
                y: 4
                width: row.width - x - 8
                sourceComponent: Rectangle {
                    implicitHeight: words.implicitHeight + words.y + 8
                    radius: Look.control
                    color: Look.notice
                    border.color: row.isCurrent ? Look.focus : Look.edge

                    Text {
                        id: home

                        x: 12
                        y: 6
                        width: parent.width - 52
                        visible: row.path !== ""
                        elide: Text.ElideMiddle
                        textFormat: Text.PlainText
                        color: Look.dim
                        font.pixelSize: 14
                        text: panel.fromLeft + row.path
                    }
                    Text {
                        id: words

                        readonly property bool onTheRight: changes.startsRight(row.line)

                        x: 12
                        y: home.visible ? home.y + home.height + 2 : 7
                        width: parent.width - 52
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        horizontalAlignment: onTheRight ? Text.AlignRight : Text.AlignLeft
                        color: Look.text
                        text: changes.fromItsSide(row.line)
                    }
                    IconButton {
                        objectName: "removeNote"
                        anchors.right: parent.right
                        anchors.rightMargin: 4
                        y: 4
                        width: 26
                        height: 26
                        sign: "M4 4l6 6M10 4l-6 6"
                        text: qsTr("Throw the note away")
                        onClicked: {
                            panel.keepNote();
                            changes.setNote(row.number, "");
                        }
                    }
                }
            }
            Loader {
                active: row.isFile
                anchors.fill: parent
                anchors.topMargin: row.above
                sourceComponent: RowLayout {
                    spacing: 8

                    FoldSign {
                        Layout.leftMargin: 10
                        Layout.alignment: Qt.AlignBaseline
                        // Its middle is that of the small letters beside it.
                        baselineOffset: 9
                        open: row.isOpen
                    }
                    Text {
                        objectName: "changedPath"
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignBaseline
                        elide: Text.ElideMiddle
                        textFormat: Text.PlainText
                        horizontalAlignment: Text.AlignLeft
                        color: Look.text
                        font.pixelSize: 15
                        text: panel.fromLeft + row.path
                    }
                    Text {
                        objectName: "changedWord"
                        Layout.alignment: Qt.AlignBaseline
                        Layout.maximumWidth: row.width / 3
                        visible: text !== ""
                        elide: Text.ElideMiddle
                        textFormat: Text.PlainText
                        color: Look.dim
                        font.pixelSize: 14
                        text: row.line
                    }
                    Counts {
                        Layout.alignment: Qt.AlignBaseline
                        added: row.added
                        removed: row.removed
                    }
                    IconButton {
                        objectName: "editChange"
                        Layout.rightMargin: 4
                        opacity: row.isCurrent ? 1 : 0.45 + 0.55 * near.share
                        implicitWidth: 28
                        implicitHeight: 28
                        sign: "M3 11l1-3l6-6l2 2l-6 6z"
                        text: qsTr("Open in the editor")
                        onClicked: changes.edit(row.index)
                    }
                }
            }
            Text {
                visible: row.number > 0 && !row.isNote && row.kind !== ChangesModel.Kind.Gap
                anchors.baseline: text.baseline
                width: list.numbers
                horizontalAlignment: Text.AlignRight
                color: Look.dim
                font: panel.workspace.codeFont
                text: row.number
            }
            Text {
                visible: row.kind === ChangesModel.Kind.Added || row.kind === ChangesModel.Kind.Removed
                x: list.numbers + 8
                anchors.baseline: text.baseline
                color: row.kind === ChangesModel.Kind.Added ? Look.finished : Look.failed
                font: panel.workspace.codeFont
                text: row.kind === ChangesModel.Kind.Added ? "+" : "\u2212"
            }
            Text {
                visible: row.kind === ChangesModel.Kind.Gap
                x: list.numbers + 8
                anchors.verticalCenter: parent.verticalCenter
                color: Look.dim
                font.pixelSize: 12
                text: "..."
            }
            Text {
                id: text

                objectName: "lineText"
                visible: !row.isFile && !row.isNote && row.kind !== ChangesModel.Kind.Gap
                x: list.numbers + 12 + metrics.advanceWidth("+ ")
                y: 1
                width: row.width - x - 10
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere
                // Also where a line goes on, which begins without that sign.
                lineHeightMode: Text.FixedHeight
                lineHeight: oneLine.implicitHeight
                textFormat: row.parts.length > 0 ? Text.StyledText : Text.PlainText
                horizontalAlignment: Text.AlignLeft
                color: row.kind === ChangesModel.Kind.Cut || row.kind === ChangesModel.Kind.Same ? Look.dim : Look.text
                font: panel.workspace.codeFont
                text: {
                    if (row.isFile || row.isNote)
                        return "";
                    return panel.fromLeft + (row.parts.length > 0 ? changes.painted(row.line, row.parts, Look.tint, Look.night) : row.line);
                }
            }
        }
        T.ScrollBar.vertical: T.ScrollBar {
            parent: panel
            x: panel.width - width - 4
            y: list.y
            height: list.height
            visible: list.contentHeight > list.height + 1
            implicitWidth: 6
            minimumSize: 0.06
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: Look.dim
            }
        }
    }
    // Where a note is written, or what can be done with those that wait.
    Item {
        id: below

        LayoutMirroring.enabled: panel.fromRight
        LayoutMirroring.childrenInherit: true
        anchors.bottom: parent.bottom
        anchors.bottomMargin: height > 0 ? 10 : 4
        x: 10
        width: parent.width - 20
        height: panel.noting ? noteBox.height : waiting.visible ? waiting.height : 0

        Rectangle {
            id: noteBox

            visible: panel.noting
            width: parent.width
            height: room.y + room.height + 12
            radius: Look.page
            color: Look.notice
            border.color: noteText.activeFocus ? Look.focus : Look.edge

            Text {
                id: place

                objectName: "notePlace"
                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.right: drop.left
                y: 10
                visible: panel.note < 0
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignLeft
                color: Look.dim
                font.pixelSize: 14
                text: panel.lines.path ? panel.fromLeft + panel.lines.path + ":" + panel.lines.place : ""
            }
            IconButton {
                id: drop

                objectName: "dropNote"
                anchors.right: parent.right
                anchors.rightMargin: 6
                y: 5
                width: 28
                height: 28
                sign: "M4 4l6 6M10 4l-6 6"
                text: qsTr("Throw the note away")
                onClicked: panel.dropNote()
            }
            Flickable {
                id: room

                function follow(area: rect) {
                    if (contentY > area.y)
                        contentY = area.y;
                    else if (contentY + height < area.y + area.height)
                        contentY = area.y + area.height - height;
                }

                anchors.left: parent.left
                anchors.leftMargin: 14
                anchors.right: parent.right
                anchors.rightMargin: place.visible ? 14 : 40
                y: place.visible ? place.y + place.height + 4 : 10
                height: Math.min(noteText.implicitHeight, 160)
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                contentHeight: noteText.implicitHeight

                TextEdit {
                    id: noteText

                    objectName: "noteText"
                    width: room.width
                    textFormat: TextEdit.PlainText
                    wrapMode: TextEdit.Wrap
                    selectByMouse: true
                    color: Look.text
                    selectionColor: Look.focus
                    selectedTextColor: Look.inkOnFocus
                    font: panel.workspace.textFont
                    Accessible.name: panel.noteHint
                    onCursorRectangleChanged: room.follow(cursorRectangle)
                    onActiveFocusChanged: if (activeFocus)
                        panel.chosen = true
                    Keys.onPressed: event => {
                        if (event.key === Qt.Key_Escape || ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier))) {
                            panel.keepNote();
                            list.forceActiveFocus();
                        } else if (event.matches(StandardKey.Undo)) {
                            side.undo();
                        } else if (event.matches(StandardKey.Redo)) {
                            side.redo();
                        } else {
                            return;
                        }
                        event.accepted = true;
                    }
                }
                Text {
                    width: room.width
                    visible: noteText.length === 0 && noteText.preeditText === ""
                    elide: Text.ElideRight
                    horizontalAlignment: panel.fromRight ? Text.AlignRight : Text.AlignLeft
                    color: Look.dim
                    font: noteText.font
                    text: panel.noteHint
                }
            }
            // Every paragraph from its own side.
            Writing {
                id: side

                document: noteText.textDocument
            }
        }
        RowLayout {
            id: waiting

            visible: changes.notes > 0 && !panel.noting
            width: parent.width

            Text {
                Layout.fillWidth: true
                Layout.leftMargin: 10
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignLeft
                color: Look.dim
                font.pixelSize: 14
                text: qsTr("Notes: %1").arg(changes.notes)
            }
            Choice {
                objectName: "useNotes"
                strong: true
                text: qsTr("Put into the message")
                onClicked: panel.messageWanted(changes.host, changes.message())
            }
        }
    }
    Text {
        LayoutMirroring.enabled: panel.fromRight
        objectName: "changesNote"
        anchors.centerIn: parent
        width: Math.min(parent.width - 64, 420)
        visible: text !== ""
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        color: Look.dim
        text: {
            switch (changes.state) {
            case ChangesModel.State.Shown:
                return changes.files > 0 ? "" : changes.since === ChangesModel.Since.Talk ? qsTr("Nothing has changed since the conversation began.") : qsTr("Nothing has changed since the last commit.");
            case ChangesModel.State.NoGit:
                return qsTr("Changes are found with Git, which is not installed here.");
            case ChangesModel.State.NotKept:
                return qsTr("This folder is not kept by Git, so nobody knows what changed in it.");
            case ChangesModel.State.Foreign:
                return qsTr("This folder belongs to another user, so Git does not read it.");
            case ChangesModel.State.Failed:
                return qsTr("Git could not say what changed.");
            case ChangesModel.State.NoTalk:
                return qsTr("%1 has not saved anything of this conversation yet.").arg(changes.talk.speaker);
            }
            return "";
        }
    }
}
