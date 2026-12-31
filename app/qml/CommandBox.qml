pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// Where commands are written while Bash waits for one. Every program has the
/// session for itself.
Rectangle {
    id: box

    required property Workspace workspace
    required property TerminalView view
    required property int session
    /// The most it may grow to.
    required property real most
    /// The person went on in Bash at this prompt.
    property int away: -1
    readonly property bool wanted: workspace.extras.includes("command_box") && !view.claude && view.prompt >= 0 && view.prompt !== away
    readonly property bool hasKeyboard: field.activeFocus
    /// As it stands on the key in any language.
    readonly property string shortcut: "Tab"
    /// The guess that this key takes.
    readonly property int first: Math.max(0, line.guesses.findIndex(guess => guess.isFile))

    function takeFocus() {
        field.forceActiveFocus();
    }
    function run() {
        const words = field.text;
        away = view.prompt;
        field.write("");
        field.chosen = -1;
        line.run(words);
    }
    /// What was written goes with the person.
    function leave() {
        const words = field.text;
        away = view.prompt;
        field.write("");
        line.put(words);
    }

    objectName: "commandBox"
    visible: false
    height: Math.min(most, field.implicitHeight + 20)
    radius: Look.page
    color: Look.notice
    border.color: hasKeyboard ? Look.focus : Look.edge

    // The keyboard moves only between the two, wherever it is just now.
    onWantedChanged: {
        if (wanted) {
            gone.stop();
            visible = true;
            if (view.focus)
                field.focus = true;
        } else {
            if (field.focus)
                view.focus = true;
            // After a quick command it is back before anybody saw it go.
            gone.restart();
        }
    }
    Component.onCompleted: visible = wanted

    Timer {
        id: gone

        interval: 150
        onTriggered: box.visible = false
    }
    Connections {
        target: box.view
        function onLineAnswered(answer, safer) {
            if (answer === TerminalView.Answer.Yes) {
                box.run();
                return;
            }
            if (answer === TerminalView.Answer.Safe) {
                field.write(safer);
                field.look();
            }
            box.takeFocus();
        }
    }
    CommandLine {
        id: line

        workspace: box.workspace
        session: box.session
        view: box.view
        field: field
        onLeft: box.leave()
        onGuessesChanged: {
            if (field.waits && guesses.length > 0)
                field.choose(0);
        }
    }
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        acceptedButtons: Qt.AllButtons
        onPressed: box.takeFocus()
        onWheel: wheel => wheel.accepted = true
    }
    Text {
        id: sign

        anchors.left: parent.left
        anchors.leftMargin: 14
        y: field.y + scroll.y + field.topPadding
        color: Look.dim
        font: field.font
        text: "›"
        Accessible.ignored: true
    }
    Flickable {
        id: scroll

        function follow(area: rect) {
            if (contentY > area.y)
                contentY = area.y;
            else if (contentY + height < area.y + area.height)
                contentY = area.y + area.height - height;
        }

        anchors.fill: parent
        anchors.topMargin: 10
        anchors.bottomMargin: 10
        anchors.leftMargin: 34
        anchors.rightMargin: speaks.visible ? 44 : 8
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        contentWidth: width
        contentHeight: field.implicitHeight
        onHeightChanged: follow(field.cursorRectangle)

        TextEdit {
            id: field

            /// What the person typed, before one of the guesses took its place.
            property string typed: ""
            /// The guess that stands here, or -1.
            property int chosen: -1
            /// The next guess is to stand here.
            property bool waits: false
            /// It is not the person who writes.
            property bool own: false

            /// What is said here is a command.
            function waitsForCommand(): bool {
                return true;
            }
            function write(words: string) {
                own = true;
                text = words;
                cursorPosition = length;
                own = false;
            }
            function choose(which: int) {
                waits = false;
                if (chosen < 0)
                    typed = text;
                chosen = which;
                write(which < 0 ? typed : line.guesses[which].line);
            }
            function look() {
                waits = false;
                chosen = -1;
                if (text.trim() === "" || text.includes("\n"))
                    line.forget();
                else
                    line.guess(text);
            }
            /// Files come first, as with this key in Bash.
            function complete() {
                if (chosen < 0 && line.guesses.length > 0)
                    choose(box.first);
                look();
            }

            objectName: "commandText"
            width: scroll.width - 8
            topPadding: 1
            bottomPadding: 1
            textFormat: TextEdit.PlainText
            wrapMode: TextEdit.Wrap
            horizontalAlignment: TextEdit.AlignLeft
            LayoutMirroring.enabled: false
            selectByMouse: true
            persistentSelection: true
            color: Look.text
            selectionColor: Look.focus
            selectedTextColor: Look.inkOnFocus
            font.family: "IBM Plex Mono"
            font.pointSize: box.workspace.textSize
            Accessible.name: hint.text
            onCursorRectangleChanged: scroll.follow(cursorRectangle)
            onActiveFocusChanged: if (activeFocus)
                box.workspace.show(box.session)
            onTextChanged: {
                // The question was about the words before.
                if (box.view.ask === TerminalView.Ask.CannotUndo)
                    box.view.answer(TerminalView.Answer.No);
                if (own)
                    return;
                if (box.view.offersFix && text !== "")
                    box.view.takeOffer(false);
                look();
            }
            Keys.onPressed: event => {
                const plain = (event.modifiers & ~Qt.KeypadModifier) === 0;
                const enters = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
                if (event.key === Qt.Key_Escape && plain) {
                    box.leave();
                } else if (enters && plain) {
                    // What can't be undone waits for a second word, and stays here
                    // until then.
                    if (!box.view.holdsLine(text))
                        box.run();
                } else if (event.key === Qt.Key_Tab && plain) {
                    complete();
                } else if (event.key === Qt.Key_Up && plain && (chosen >= 0 || !text.slice(0, cursorPosition).includes("\n"))) {
                    if (line.guesses.length > 0) {
                        choose(Math.min(chosen + 1, line.guesses.length - 1));
                    } else if (text === "") {
                        waits = true;
                        line.guess("");
                    }
                } else if (event.key === Qt.Key_Down && plain && chosen >= 0) {
                    choose(chosen - 1);
                    if (text === "")
                        line.forget();
                } else if (event.matches(StandardKey.Copy) && selectedText === "") {
                    write("");
                    look();
                } else {
                    return;
                }
                event.accepted = true;
            }
        }
        Text {
            id: hint

            topPadding: field.topPadding
            width: field.width
            visible: field.length === 0 && field.preeditText === ""
            elide: Text.ElideRight
            horizontalAlignment: Application.layoutDirection === Qt.RightToLeft ? Text.AlignRight : Text.AlignLeft
            color: Look.dim
            text: qsTr("Command for Bash. Esc goes on in Bash itself.")
        }
    }
    SpeakButton {
        id: speaks

        objectName: "commandSpeak"
        anchors.right: parent.right
        anchors.rightMargin: 6
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 5
        workspace: box.workspace
        into: field
    }
    Rectangle {
        id: found

        objectName: "commandGuesses"
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.top
        anchors.bottomMargin: 6
        visible: box.wanted && rows.count > 0
        height: rows.height + 12
        radius: Look.page
        color: Look.notice
        border.color: Look.edge

        // The likeliest is the nearest to what is written.
        ListView {
            id: rows

            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: 6
            y: 6
            height: contentHeight
            interactive: false
            verticalLayoutDirection: ListView.BottomToTop
            model: line.guesses
            delegate: Ground {
                id: guess

                required property var modelData
                required property int index
                readonly property string line: modelData.line
                /// It begins on the left, whatever it begins with.
                readonly property string shown: "\u200e" + modelData.shown

                objectName: "commandGuess"
                width: rows.width
                height: 30
                radius: Look.control
                over: index === field.chosen || under.hovered
                ink: Look.button
                Accessible.role: Accessible.ListItem
                Accessible.name: line
                Accessible.selected: index === field.chosen

                HoverHandler {
                    id: under

                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    onTapped: {
                        field.choose(guess.index);
                        field.look();
                        box.takeFocus();
                    }
                }
                Text {
                    anchors.left: parent.left
                    anchors.leftMargin: 22
                    anchors.right: about.left
                    anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignLeft
                    textFormat: Text.PlainText
                    color: Look.text
                    font.family: "IBM Plex Mono"
                    text: guess.shown
                }
                Row {
                    id: about

                    anchors.right: parent.right
                    anchors.rightMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: guess.modelData.isFile
                        color: Look.dim
                        font.pixelSize: 14
                        text: guess.line.endsWith("/") ? qsTr("Folder") : qsTr("File")
                    }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: field.chosen < 0 && guess.index === box.first
                        width: key.implicitWidth + 14
                        height: 22
                        radius: 6
                        color: Look.button

                        Text {
                            id: key

                            anchors.centerIn: parent
                            color: Look.dim
                            font.pixelSize: 14
                            text: box.shortcut
                        }
                    }
                }
            }
        }
    }
}
