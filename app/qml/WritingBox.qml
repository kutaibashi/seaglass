pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Templates as T
import Seaglass

/// Where long messages to an AI are written.
Rectangle {
    id: box

    required property Workspace workspace
    required property TerminalView view
    required property int session
    /// The AI that gets them, or empty while none runs.
    required property string speaker
    /// The last one that was there.
    property string name: "Claude"
    /// The most it may grow to.
    required property real most
    readonly property bool hasKeyboard: field.activeFocus
    /// The keyboard was here last, not in the session.
    property bool chosen: false
    readonly property bool blank: field.text.trim() === "" && writing.pictures.length === 0
    readonly property bool onlyCopies: writing.may === Writing.May.Unknown || writing.may === Writing.May.Nobody

    function open() {
        if (!visible) {
            visible = true;
            if (!field.known) {
                field.text = writing.draft();
                field.known = true;
                writing.begin();
                field.cursorPosition = field.length;
            }
            writing.open = true;
        } else if (hasKeyboard) {
            close();
            return;
        }
        takeFocus();
    }
    function close() {
        // It may have gone to something that covers the session.
        const had = field.focus;
        writing.open = false;
        visible = false;
        chosen = false;
        if (had && workspace.focused === session)
            view.forceActiveFocus();
    }
    /// Puts words behind what is there. Returns whether it could.
    function add(words: string): bool {
        if (writing.sending)
            return false;
        if (!visible)
            open();
        const between = field.length === 0 ? "" : field.text.endsWith("\n") ? "\n" : "\n\n";
        field.insert(field.length, between + words);
        field.cursorPosition = field.length;
        takeFocus();
        return true;
    }
    function takeFocus() {
        chosen = true;
        field.forceActiveFocus();
    }

    onSpeakerChanged: if (speaker !== "")
        name = speaker
    Component.onCompleted: if (speaker !== "")
        name = speaker

    objectName: "writingBox"
    visible: false
    height: Math.min(most, field.implicitHeight + below.height + 26 + (pictures.visible ? pictures.height + 10 : 0))
    radius: Look.page
    color: Look.notice
    border.color: hasKeyboard ? Look.focus : Look.edge

    Writing {
        id: writing

        workspace: box.workspace
        session: box.session
        document: field.textDocument
        onSent: {
            writing.clear();
            box.close();
        }
        onHandedOver: {
            box.chosen = false;
            if (field.focus && box.workspace.focused === box.session)
                box.view.forceActiveFocus();
        }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onPressed: box.takeFocus()
        onWheel: wheel => wheel.accepted = true
    }
    DropArea {
        anchors.fill: parent
        onEntered: drag => drag.accepted = drag.hasUrls || drag.hasText || drag.formats.includes("image/png")
        onDropped: drop => {
            const picture = drop.formats.includes("image/png") ? drop.getDataAsArrayBuffer("image/png") : new ArrayBuffer(0);
            const words = writing.drop(drop.urls, picture, drop.text);
            if (words)
                field.insert(field.cursorPosition, words);
            // It stays where it came from.
            drop.accept(Qt.CopyAction);
            box.takeFocus();
        }
    }
    ListView {
        id: pictures

        objectName: "writingPictures"
        anchors.top: parent.top
        anchors.topMargin: 12
        anchors.left: parent.left
        anchors.leftMargin: 14
        anchors.right: parent.right
        anchors.rightMargin: 14
        height: 64
        visible: count > 0
        orientation: ListView.Horizontal
        layoutDirection: Application.layoutDirection
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        spacing: 8
        model: writing.pictures
        onCountChanged: positionViewAtEnd()
        delegate: Rectangle {
            id: picture

            required property url modelData
            required property int index

            objectName: "writingPicture"
            width: 88
            height: 64
            radius: Look.control
            color: Look.button
            Accessible.role: Accessible.Graphic
            Accessible.name: decodeURIComponent(modelData.toString().replace(/.*\//, ""))

            Text {
                anchors.fill: parent
                anchors.margins: 6
                visible: image.status === Image.Error
                verticalAlignment: Text.AlignBottom
                elide: Text.ElideMiddle
                textFormat: Text.PlainText
                color: Look.dim
                font.pixelSize: 13
                text: picture.Accessible.name
            }
            Image {
                id: image

                anchors.fill: parent
                anchors.margins: 3
                asynchronous: true
                autoTransform: true
                fillMode: Image.PreserveAspectFit
                sourceSize: Qt.size(82 * Screen.devicePixelRatio, 58 * Screen.devicePixelRatio)
                source: picture.modelData
            }
            Rectangle {
                anchors.fill: remove
                radius: width / 2
                visible: remove.visible
                color: Look.notice
                opacity: 0.85
            }
            IconButton {
                id: remove

                objectName: "removePicture"
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.margins: 3
                width: 22
                height: 22
                visible: !writing.sending
                ink: Look.text
                sign: "M4 4l6 6M10 4l-6 6"
                text: qsTr("Take the picture out")
                onClicked: writing.removePicture(picture.index)
            }
        }
    }
    Flickable {
        id: scroll

        function follow(area: rect) {
            if (contentY > area.y)
                contentY = area.y;
            else if (contentY + height < area.y + area.height)
                contentY = area.y + area.height - height;
        }

        anchors.top: pictures.visible ? pictures.bottom : parent.top
        anchors.topMargin: pictures.visible ? 10 : 12
        anchors.bottom: below.top
        anchors.bottomMargin: 6
        anchors.left: parent.left
        anchors.leftMargin: 18
        anchors.right: parent.right
        anchors.rightMargin: 6
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: field.implicitHeight
        onHeightChanged: follow(field.cursorRectangle)

        TextEdit {
            id: field

            function pastePictures(): bool {
                return writing.paste();
            }

            /// Its draft was read.
            property bool known: false

            objectName: "writingText"
            // The bar beside it hides no letter.
            width: scroll.width - 12
            // Never less than two lines.
            height: Math.max(implicitHeight, scroll.height)
            topPadding: 2
            bottomPadding: 2
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.Wrap
            selectByMouse: true
            persistentSelection: true
            readOnly: writing.sending
            color: writing.sending ? Look.dim : Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            font: box.workspace.textFont
            Accessible.name: hint.text
            onCursorRectangleChanged: scroll.follow(cursorRectangle)
            onActiveFocusChanged: if (activeFocus) {
                box.chosen = true;
                box.workspace.show(box.session);
            }
            Keys.onPressed: event => {
                if (event.key === Qt.Key_Escape) {
                    if (writing.sending)
                        writing.stop();
                    else
                        box.close();
                } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && event.modifiers & Qt.ControlModifier) {
                    if (!box.blank)
                        writing.send();
                } else if (event.matches(StandardKey.Paste)) {
                    if (!writing.paste())
                        return;
                } else if (event.matches(StandardKey.Undo)) {
                    if (!readOnly)
                        writing.undo();
                } else if (event.matches(StandardKey.Redo)) {
                    if (!readOnly)
                        writing.redo();
                } else if ((event.key === Qt.Key_Left || event.key === Qt.Key_Right) && (event.modifiers & ~(Qt.ShiftModifier | Qt.KeypadModifier)) === 0) {
                    const selects = event.modifiers & Qt.ShiftModifier;
                    const to = selectedText && !selects ? -1 : writing.beyond(cursorPosition, event.key === Qt.Key_Left);
                    if (to < 0)
                        return;
                    if (selects)
                        moveCursorSelection(to, TextEdit.SelectCharacters);
                    else
                        cursorPosition = to;
                } else {
                    return;
                }
                event.accepted = true;
            }
        }
        Text {
            id: hint

            objectName: "writingHint"
            width: field.width
            topPadding: 2
            visible: field.length === 0 && field.preeditText === ""
            elide: Text.ElideRight
            horizontalAlignment: Application.layoutDirection === Qt.RightToLeft ? Text.AlignRight : Text.AlignLeft
            color: Look.dim
            font: field.font
            text: qsTr("Message to %1").arg(box.name)
        }
        T.ScrollBar.vertical: T.ScrollBar {
            visible: scroll.contentHeight > scroll.height + 1
            implicitWidth: 6
            minimumSize: 0.1
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: Look.dim
            }
        }
    }
    Item {
        id: below

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        anchors.left: parent.left
        anchors.leftMargin: 18
        anchors.right: parent.right
        anchors.rightMargin: 8
        height: Math.max(buttons.height, note.implicitHeight)

        Text {
            id: note

            objectName: "writingNote"
            anchors.left: parent.left
            anchors.right: buttons.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            visible: text !== ""
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: writing.result === Writing.Result.Nothing ? Look.dim : Look.failed
            text: {
                if (writing.sending)
                    return qsTr("Sending: %1%").arg(writing.done);
                switch (writing.result) {
                case Writing.Result.Changed:
                    return qsTr("Sending stopped, because %1 began something else. A part may stand in its own box.").arg(box.name);
                case Writing.Result.NotShown:
                    return qsTr("The text did not appear in %1's box, so it was not sent.").arg(box.name);
                case Writing.Result.NoPicture:
                    return qsTr("%1 did not take a picture, so nothing was sent. Its path may stand in %1's own box.").arg(box.name);
                case Writing.Result.NotSaved:
                    return qsTr("The picture can't be saved, so %1 can't have it.").arg(box.name);
                case Writing.Result.Gone:
                    return qsTr("A picture is no longer there, so nothing was sent.");
                case Writing.Result.Held:
                    return qsTr("%1's box had text already. This one stands behind it. Check both there and press Enter.").arg(box.name);
                case Writing.Result.Stopped:
                    return qsTr("Sending was stopped. A part may stand in %1's own box.").arg(box.name);
                }
                switch (writing.may) {
                case Writing.May.Working:
                    return qsTr("%1 is still working. Sending is possible once it is done.").arg(box.name);
                case Writing.May.Asks:
                    return qsTr("%1 asks something. Its question needs an answer first.").arg(box.name);
                case Writing.May.Unknown:
                    return qsTr("%1 doesn't say whether it is at rest, so the text can only be copied.").arg(box.name);
                case Writing.May.Nobody:
                    return qsTr("%1 no longer runs here.").arg(box.name);
                }
                return "";
            }
        }
        Row {
            id: buttons

            anchors.right: parent.right
            anchors.bottom: parent.bottom
            spacing: 6

            Choice {
                objectName: "copyDraft"
                visible: box.onlyCopies
                enabled: !box.blank
                opacity: enabled ? 1 : 0.5
                focusPolicy: Qt.NoFocus
                strong: true
                text: qsTr("Copy")
                onClicked: writing.copy()
            }
            Choice {
                objectName: "stopSending"
                visible: writing.sending
                focusPolicy: Qt.NoFocus
                text: qsTr("Stop")
                onClicked: writing.stop()
            }
            Choice {
                objectName: "send"
                visible: !writing.sending
                enabled: writing.may === Writing.May.Yes && writing.result !== Writing.Result.Held && !box.blank
                opacity: enabled ? 1 : 0.5
                focusPolicy: Qt.NoFocus
                strong: !box.onlyCopies
                text: qsTr("Send")
                keys: "Ctrl+Enter"
                onClicked: writing.send()
            }
            SpeakButton {
                objectName: "writingSpeak"
                anchors.verticalCenter: parent.verticalCenter
                visible: wanted && !writing.sending
                workspace: box.workspace
                into: field
            }
            IconButton {
                id: savedButton

                objectName: "openSaved"
                anchors.verticalCenter: parent.verticalCenter
                visible: !writing.sending
                sign: "M3.5 1.5h7v11L7 9.8l-3.5 2.7z"
                text: qsTr("Saved messages")
                onClicked: saved.visible ? saved.close() : saved.open()

                SavedMessages {
                    id: saved

                    // Above the box, which stays in sight.
                    x: savedButton.width - width
                    y: savedButton.mapFromItem(box, 0, 0).y - height - 8
                    workspace: box.workspace
                    session: box.session
                    written: field.text
                    onChosen: words => box.add(words)
                    onClosed: if (box.visible)
                        box.takeFocus()
                }
            }
            IconButton {
                objectName: "closeWriting"
                anchors.verticalCenter: parent.verticalCenter
                sign: "M3 3l8 8M11 3l-8 8"
                text: qsTr("Close and keep the draft")
                onClicked: box.close()
            }
        }
    }
}
