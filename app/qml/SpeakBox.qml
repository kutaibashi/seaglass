import QtQuick
import Seaglass

/// What the person says, as it is understood, over the place where it will go. The
/// text is put there only when it is whole, and nothing is ever sent by it.
Item {
    id: box

    required property Workspace workspace
    required property WindowKeys keys
    /// The session that gets it when the keyboard is nowhere to write.
    property Item session: null
    readonly property alias voice: voice
    readonly property bool listens: voice.state === Voice.State.Listening
    /// Where it goes.
    property Item target: null
    /// The place of the cursor there, in the window.
    property rect spot

    function canWrite(item: Item): bool {
        return item instanceof TerminalView || ((item instanceof TextInput || item instanceof TextEdit) && !item.readOnly);
    }
    /// `place` gets the text, or else what has the keyboard.
    function begin(held: bool, place: Item) {
        if (voice.state !== Voice.State.Off)
            return;
        // It also goes on there afterwards.
        place?.forceActiveFocus();
        const focused = Window.activeFocusItem;
        target = canWrite(focused) ? focused : session;
        spot = target === focused && target ? Qt.inputMethod.cursorRectangle : Qt.rect(0, 0, 0, 0);
        voice.begin(held, target?.waitsForCommand?.() ?? false);
    }
    function put(text: string) {
        const item = target;
        target = null;
        if (item instanceof TerminalView && item.ending === "") {
            item.putSpoken(text);
        } else if (item && !(item instanceof TerminalView) && canWrite(item) && item.visible) {
            const field = item as TextInput ?? item as TextEdit;
            if (field.selectedText !== "")
                field.remove(field.selectionStart, field.selectionEnd);
            const at = field.cursorPosition;
            const before = at > 0 ? field.getText(at - 1, at) : "";
            field.insert(at, (before.trim() !== "" ? " " : "") + text);
        } else {
            voice.copy(text);
            voice.say(qsTr("Its place is gone, so the text is copied. You can paste it."));
        }
    }

    /// Nobody is heard while the window is out of sight.
    readonly property bool seen: Window.visibility !== Window.Hidden && Window.visibility !== Window.Minimized

    onSeenChanged: if (!seen)
        voice.finish()
    objectName: "speakBox"
    anchors.fill: parent

    Voice {
        id: voice

        objectName: "voice"
        workspace: box.workspace
        onWritten: text => box.put(text)
    }
    Binding {
        target: Speaking
        property: "into"
        when: voice.state !== Voice.State.Off
        value: box.target
        restoreMode: Binding.RestoreValue
    }
    Connections {
        target: Speaking

        // Each window hears only its own buttons.
        function onPressed(place: Item) {
            if (place?.Window.window !== box.Window.window)
                return;
            if (voice.state === Voice.State.Off)
                box.begin(true, place);
            else
                voice.press();
        }
        function onReleased() {
            voice.release();
        }
    }
    Binding {
        target: box.keys
        property: "speaking"
        value: box.listens || voice.state === Voice.State.Finishing
    }
    Connections {
        target: box.keys

        function onSpeakPressed() {
            if (voice.state === Voice.State.Off)
                box.begin(true, null);
            else
                voice.press();
        }
        function onSpeakReleased() {
            voice.release();
        }
        function onSpeakEnded() {
            voice.finish();
        }
        function onSpeakDropped() {
            voice.cancel();
        }
    }
    Rectangle {
        id: card

        readonly property bool wanted: voice.state !== Voice.State.Off || voice.note !== ""
        readonly property bool says: voice.sure !== "" || voice.open !== ""
        /// Around the middle of where it goes.
        readonly property point middle: box.target ? box.target.mapToItem(box, box.target.width / 2, 0) : Qt.point(box.width / 2, 0)
        /// Below its line, where nothing is written yet, or else above it. Which
        /// of them doesn't change while words come.
        readonly property real below: box.spot.y + 1.8 * box.spot.height
        readonly property bool hasRoom: below + 180 < box.height

        objectName: "speakCard"
        width: Math.min(600, box.width - 48)
        height: inside.height + 28
        x: Math.max(24, Math.min(box.width - width - 24, (moved ? moved.x : middle.x) - width / 2))
        y: Math.max(12, Math.min(box.height - height - 12, box.spot.height === 0 ? box.height - height - 60 : hasRoom ? below : box.spot.y - height - 1.6 * box.spot.height))
        visible: opacity > 0
        opacity: wanted ? 1 : 0
        radius: Look.page
        color: Look.notice
        border.color: Look.rim
        Accessible.role: Accessible.AlertMessage
        Accessible.name: voice.note !== "" ? voice.note : foot.text

        /// Its place stays while it goes away.
        property var moved: null

        onMiddleChanged: if (box.target)
            moved = middle

        Behavior on opacity {
            enabled: Look.moves

            NumberAnimation {
                duration: 110
            }
        }
        // It lies over a session, which must not take the mouse.
        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
            cursorShape: Qt.ArrowCursor
        }
        Column {
            id: inside

            x: 16
            y: 14
            width: parent.width - 32
            spacing: 8

            Text {
                objectName: "speakNote"
                width: parent.width
                visible: voice.state === Voice.State.Off
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                color: Look.text
                text: voice.note
            }
            // Its last lines: what was said just now.
            Item {
                width: parent.width
                height: Math.min(words.implicitHeight, 4 * metrics.lineSpacing + 2)
                visible: voice.state !== Voice.State.Off && card.says
                clip: true

                Text {
                    id: words

                    function safe(text: string): string {
                        return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
                    }

                    objectName: "speakWords"
                    anchors.bottom: parent.bottom
                    width: parent.width
                    // Each language begins on its own side.
                    LayoutMirroring.enabled: false
                    horizontalAlignment: voice.language === "ar" ? Text.AlignRight : Text.AlignLeft
                    wrapMode: Text.Wrap
                    textFormat: Text.StyledText
                    color: Look.text
                    text: safe(voice.sure) + (voice.open === "" ? "" : (voice.sure === "" ? "" : " ") + "<font color=\"" + Look.dim + "\">" + safe(voice.open) + "</font>")

                    FontMetrics {
                        id: metrics

                        font: words.font
                    }
                }
            }
            Item {
                width: parent.width
                height: Math.max(foot.implicitHeight, deeds.height)
                visible: voice.state !== Voice.State.Off

                Row {
                    id: bars

                    objectName: "speakLevels"
                    anchors.left: parent.left
                    anchors.verticalCenter: parent.verticalCenter
                    height: 20
                    spacing: 2
                    opacity: box.listens ? 1 : 0.4

                    Repeater {
                        model: voice.levels.length
                        delegate: Rectangle {
                            required property int index

                            anchors.verticalCenter: parent.verticalCenter
                            width: 3
                            height: 3 + 17 * (voice.levels[index] ?? 0)
                            radius: 1.5
                            color: Look.focus
                        }
                    }
                }
                Text {
                    id: foot

                    readonly property string how: voice.handsFree ? qsTr("%1 ends it, Esc throws it away").arg(box.workspace.isolated(box.workspace.keysOf(Workspace.Act.Speak))) : qsTr("Let go to end it, Esc throws it away")

                    objectName: "speakFoot"
                    anchors.left: bars.right
                    anchors.right: tongue.left
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    anchors.verticalCenter: parent.verticalCenter
                    horizontalAlignment: Text.AlignLeft
                    wrapMode: Text.Wrap
                    color: Look.dim
                    font.pixelSize: 15
                    text: box.listens ? how : qsTr("Writing it down…")
                }
                Text {
                    id: tongue

                    objectName: "speakLanguage"
                    anchors.right: deeds.left
                    anchors.rightMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    color: Look.dim
                    font.pixelSize: 15
                    text: voice.language === "ar" ? qsTr("Arabic") : voice.language === "en" ? qsTr("English") : ""
                }
                Row {
                    id: deeds

                    anchors.right: parent.right
                    anchors.rightMargin: -6
                    anchors.verticalCenter: parent.verticalCenter

                    IconButton {
                        objectName: "speakDrop"
                        sign: "M3 3l8 8M11 3l-8 8"
                        text: qsTr("Throw it away")
                        onClicked: voice.cancel()
                    }
                    IconButton {
                        objectName: "speakDone"
                        visible: box.listens
                        ink: Look.focus
                        wide: 2
                        sign: "M2 7.5l3.5 3.5L12 3.5"
                        text: qsTr("Stop and write it down")
                        onClicked: voice.finish()
                    }
                }
            }
        }
    }
}
