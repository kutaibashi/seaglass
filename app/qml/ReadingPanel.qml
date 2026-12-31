pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Templates as T
import Seaglass

/// Claude's replies, or a Markdown file, as a page beside the session.
Rectangle {
    id: panel

    required property Workspace workspace
    /// There is room for both. Without it, the panel lies over the session.
    required property bool beside
    required property bool blurred
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// The keyboard was here last, not in a session.
    property bool chosen: false
    readonly property bool hasKeyboard: field.activeFocus

    /// The keyboard is free.
    signal finished

    /// Opens it, or gives it the keyboard, or closes it when it has that.
    function toggle() {
        if (visible && hasKeyboard) {
            close();
            return;
        }
        if (!visible && !reading.openFor(workspace.focused)) {
            workspace.advise(qsTr("There is no reply to read. Claude Code has not run in this session yet."));
            return;
        }
        takeFocus();
    }
    /// Shows a conversation, whoever holds it.
    function showTalk(session: int, account: string, conversation: string, folder: string) {
        reading.openTalk(session > 0 ? session : workspace.focused, session, account, conversation, folder);
        takeFocus();
    }
    /// Shows the reply to a message of a session.
    function showAt(session: int, place: real) {
        if (reading.openAt(session, place))
            takeFocus();
    }
    /// Shows a Markdown file.
    function showFile(file: url) {
        reading.openFile(workspace.focused, file);
        takeFocus();
    }
    /// The same for a program in a session. Typing goes on where it was.
    function offerFile(session: int, file: url) {
        reading.openFile(session, file);
    }
    function close() {
        if (!reading.open)
            return;
        chosen = false;
        reading.close();
        finished();
    }
    function copy() {
        reading.copy();
    }
    function takeFocus() {
        chosen = true;
        if (question.visible)
            cancel.forceActiveFocus();
        else
            field.forceActiveFocus();
    }

    /// The session it belongs to.
    readonly property alias host: reading.host

    objectName: "reading"
    // It belongs to its session and goes out of sight with it.
    visible: reading.open && (reading.host === 0 || (beside ? workspace.shown.indexOf(reading.host) >= 0 : workspace.focused === reading.host))
    radius: Look.page
    color: Look.glass(Look.session, Look.sessionSolid, blurred)
    border.color: hasKeyboard ? Look.focus : Look.edge
    onVisibleChanged: if (visible && !beside)
        takeFocus()
    // Nobody should type into a session that is covered.
    onBesideChanged: if (visible && !beside)
        takeFocus()

    Reading {
        id: reading

        workspace: panel.workspace
        document: field.textDocument
        watched: panel.visible
        scrolled: page.contentY > page.originY + 1
        position: page.contentY - page.originY
        selectionStart: field.selectionStart
        selectionEnd: field.selectionEnd
        dim: Look.dim
        link: Look.focus
        code: Look.button
        textSize: panel.workspace.textSize
        naskh: panel.workspace.naskh
        onTurned: {
            page.contentY = page.originY + reading.start;
            measureSoon.restart();
        }
        onWriting: page.kept = page.contentY
        onWritten: page.contentY = Math.max(page.originY, Math.min(page.kept, page.lowest))
        onAskedChanged: if (reading.asked)
            cancel.forceActiveFocus()
        else if (panel.chosen)
            field.forceActiveFocus()
    }
    // The text is laid out anew after its size has changed.
    Timer {
        id: measureSoon

        interval: 0
        onTriggered: reading.measure()
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onPressed: panel.takeFocus()
        onWheel: wheel => wheel.accepted = true
    }
    RowLayout {
        id: head

        LayoutMirroring.enabled: panel.fromRight
        LayoutMirroring.childrenInherit: true
        anchors.top: parent.top
        anchors.topMargin: 8
        anchors.left: parent.left
        anchors.leftMargin: 10
        anchors.right: parent.right
        anchors.rightMargin: 10
        height: 34
        spacing: 2

        IconButton {
            objectName: "olderReply"
            enabled: reading.hasOlder
            opacity: enabled ? 1 : 0.35
            sign: panel.fromRight ? "M5 2l5 5l-5 5" : "M9 2l-5 5l5 5"
            text: reading.file ? qsTr("Back") : qsTr("Earlier reply")
            onClicked: reading.older()
        }
        IconButton {
            objectName: "newerReply"
            visible: !reading.file
            enabled: reading.hasNewer
            opacity: enabled ? 1 : 0.35
            sign: panel.fromRight ? "M9 2l-5 5l5 5" : "M5 2l5 5l-5 5"
            text: qsTr("Later reply")
            onClicked: reading.newer()
        }
        Text {
            objectName: "readingQuestion"
            Layout.fillWidth: true
            Layout.leftMargin: 6
            elide: Text.ElideRight
            maximumLineCount: 1
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 15
            font.weight: Font.DemiBold
            text: reading.question
        }
        Text {
            Layout.leftMargin: 8
            Layout.rightMargin: 4
            color: Look.dim
            font.pixelSize: 14
            text: reading.time
        }
        IconButton {
            objectName: "editFile"
            visible: reading.file !== ""
            sign: "M3 11l1-3l6-6l2 2l-6 6z"
            text: qsTr("Open in the editor")
            onClicked: reading.edit()
        }
        IconButton {
            objectName: "closeReading"
            sign: "M3 3l8 8M11 3l-8 8"
            text: qsTr("Close the page")
            onClicked: panel.close()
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
    Flickable {
        id: page

        /// Where it stood before its text changed.
        property real kept: 0
        readonly property real lowest: originY + Math.max(0, contentHeight - height)

        function scroll(by: real) {
            contentY = Math.max(originY, Math.min(contentY + by, lowest));
        }
        function follow(area: rect) {
            const top = area.y + field.y;
            if (contentY > top)
                contentY = top;
            else if (contentY + height < top + area.height)
                contentY = top + area.height - height;
        }

        objectName: "readingPage"
        anchors.top: head.bottom
        anchors.topMargin: 7
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 12
        x: 24
        width: parent.width - 48
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: field.y + field.implicitHeight + (cut.visible ? cut.height : 0) + 12

        PageMarks {
            y: field.y
            bars: reading.bars
            codes: reading.codes
            lines: reading.lines
            signs: reading.signs
            textSize: panel.workspace.textSize
        }
        TextEdit {
            id: field

            objectName: "readingText"
            y: 14
            width: page.width
            readOnly: true
            textFormat: TextEdit.RichText
            wrapMode: TextEdit.Wrap
            selectByMouse: true
            persistentSelection: true
            color: Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            font: panel.workspace.textFont
            tabStopDistance: metrics.advanceWidth("0000")
            Accessible.name: reading.file ? reading.question : qsTr("Claude's reply")
            onWidthChanged: measureSoon.restart()
            onContentHeightChanged: measureSoon.restart()
            // While the mouse chooses beyond the edge.
            onCursorRectangleChanged: if (pressed.pressed)
                page.follow(cursorRectangle)
            onActiveFocusChanged: if (activeFocus)
                panel.chosen = true
            onLinkActivated: link => reading.follow(link)
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Escape) {
                    panel.close();
                } else if ((event.key === Qt.Key_Left || event.key === Qt.Key_Right) && event.modifiers & Qt.AltModifier) {
                    if ((event.key === Qt.Key_Left) !== panel.fromRight)
                        reading.older();
                    else
                        reading.newer();
                } else if (event.matches(StandardKey.SelectAll)) {
                    selectAll();
                } else if (event.matches(StandardKey.Copy)) {
                    reading.copy();
                } else if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) {
                    return;
                } else if (event.key === Qt.Key_Up) {
                    page.scroll(-60);
                } else if (event.key === Qt.Key_Down) {
                    page.scroll(60);
                } else if (event.key === Qt.Key_PageUp || (event.key === Qt.Key_Space && event.modifiers & Qt.ShiftModifier)) {
                    page.scroll(40 - page.height);
                } else if (event.key === Qt.Key_PageDown || event.key === Qt.Key_Space) {
                    page.scroll(page.height - 40);
                } else if (event.key === Qt.Key_Home) {
                    page.contentY = page.originY;
                } else if (event.key === Qt.Key_End) {
                    page.contentY = page.lowest;
                } else {
                    return;
                }
                event.accepted = true;
            }

            HoverHandler {
                cursorShape: field.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor
            }
            PointHandler {
                id: pressed

                readonly property bool pressed: active

                acceptedButtons: Qt.LeftButton
            }
            FontMetrics {
                id: metrics

                font.family: "IBM Plex Mono"
                font.pointSize: panel.workspace.textSize
            }
        }
        Repeater {
            model: reading.codes
            delegate: IconButton {
                id: copyCode

                required property var modelData
                required property int index
                /// It was pressed a moment ago.
                property bool done: false

                objectName: "copyCode"
                x: modelData.x + modelData.width - width - 6
                y: field.y + modelData.y + 6
                sign: done ? "M2 7l4 4l6-8" : "M5 5h7v7h-7zM9 5v-3h-7v7h3"
                text: qsTr("Copy the code")
                onClicked: {
                    reading.copyCode(index);
                    done = true;
                    calm.restart();
                }

                Timer {
                    id: calm

                    interval: 1200
                    onTriggered: copyCode.done = false
                }
            }
        }
        Text {
            id: cut

            LayoutMirroring.enabled: panel.fromRight
            y: field.y + field.implicitHeight
            width: page.width
            topPadding: 8
            visible: reading.cut
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            text: reading.file ? qsTr("The file goes on, but it is too long for this page.") : qsTr("The reply goes on, but it is too long for this page.")
        }
        T.ScrollBar.vertical: T.ScrollBar {
            parent: panel
            x: panel.fromRight ? 8 : panel.width - width - 8
            y: page.y
            height: page.height
            visible: page.contentHeight > page.height + 1
            implicitWidth: 6
            minimumSize: 0.06
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: Look.dim
            }
        }
    }
    Text {
        LayoutMirroring.enabled: panel.fromRight
        objectName: "readingNote"
        anchors.centerIn: parent
        width: Math.min(parent.width - 64, 420)
        visible: text !== ""
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        color: Look.dim
        text: {
            if (reading.file) {
                const name = panel.workspace.isolated(reading.question);
                return reading.state === Reading.State.Unsaved ? qsTr("%1 can't be read. The file may be gone.").arg(name) : reading.state === Reading.State.NoReply ? qsTr("%1 is empty.").arg(name) : "";
            }
            switch (reading.state) {
            case Reading.State.Unsaved:
                return qsTr("Claude Code has not saved anything of this conversation yet.");
            case Reading.State.NoReply:
                return qsTr("Claude has not replied yet.");
            }
            return "";
        }
    }
    Choice {
        objectName: "newestReply"
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.top: page.top
        anchors.topMargin: 8
        visible: reading.newWaits
        focusPolicy: Qt.NoFocus
        strong: true
        text: qsTr("New reply")
        onClicked: {
            field.deselect();
            reading.toNewest();
        }
    }
    // Where a link leads, before anybody follows it.
    Rectangle {
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 10
        x: panel.fromRight ? parent.width - width - 12 : 12
        visible: address.text !== "" && !question.visible
        width: address.width + 20
        height: address.height + 10
        radius: Look.control
        color: Look.notice
        border.color: Look.edge

        Text {
            id: address

            objectName: "linkAddress"
            anchors.centerIn: parent
            width: Math.min(implicitWidth, panel.width - 44)
            elide: Text.ElideMiddle
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.dim
            font.family: "IBM Plex Mono"
            font.pixelSize: 14
            text: field.hoveredLink ? reading.addressOf(field.hoveredLink) : ""
        }
    }
    Rectangle {
        id: question

        LayoutMirroring.enabled: panel.fromRight
        LayoutMirroring.childrenInherit: true
        objectName: "linkQuestion"
        visible: reading.asked !== ""
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 24
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width - 48
        height: asked.implicitHeight + 32
        radius: Look.page
        color: Look.notice
        border.color: Look.edge
        Keys.onEscapePressed: reading.answer(false)

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.ArrowCursor
        }
        ColumnLayout {
            id: asked

            anchors.fill: parent
            anchors.margins: 16
            spacing: 12

            Text {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                horizontalAlignment: Text.AlignLeft
                color: Look.text
                font.weight: Font.DemiBold
                text: qsTr("This link leads to another address than the one it shows.")
            }
            Text {
                LayoutMirroring.enabled: false
                objectName: "linkAsked"
                Layout.fillWidth: true
                wrapMode: Text.WrapAnywhere
                maximumLineCount: 8
                elide: Text.ElideRight
                horizontalAlignment: Text.AlignLeft
                textFormat: Text.PlainText
                color: Look.dim
                font.family: "IBM Plex Mono"
                text: reading.asked
            }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 8

                Choice {
                    id: cancel

                    text: qsTr("Cancel")
                    onClicked: reading.answer(false)
                }
                Choice {
                    objectName: "openLink"
                    text: qsTr("Open")
                    onClicked: reading.answer(true)
                }
            }
        }
    }
}
