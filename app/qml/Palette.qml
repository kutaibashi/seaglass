pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// Finds anything there is, and goes there or does it. The bar at the upper edge
/// opens into it, and beside the list stands what the current row holds.
Item {
    // Not "palette": texts have one of their own since Qt 6.12.
    id: finder

    required property Workspace workspace
    /// The page of the settings, which are found here, too.
    required property SettingsPanel settings
    /// Where the bar stands that it grows out of.
    property real barX: 0
    property real barWidth: width
    /// There is room for the list and what its rows hold.
    readonly property bool wide: card.whole >= 780
    /// As what it was opened.
    property int began: Library.Kind.All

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
    /// Claude is to begin with these words.
    signal startAsked(string words)

    function open(kind = Library.Kind.All) {
        if (visible && began === kind) {
            close();
            return;
        }
        began = kind;
        library.settings = settings.entries();
        library.kind = kind;
        // First, so that what searches below it has stopped.
        visible = true;
        library.open = true;
        field.text = "";
        takeFocus();
        if (Look.moves)
            grows.restart();
    }
    /// Opens it with something to look for.
    function look(words: string) {
        if (!visible)
            open();
        field.text = words;
    }
    function takeFocus() {
        field.forceActiveFocus();
    }
    function close() {
        if (!visible)
            return;
        library.open = false;
        visible = false;
        closed();
    }

    objectName: "palette"
    visible: false

    Library {
        id: library

        workspace: finder.workspace
        accent: Look.focus
        onAsked: act => finder.asked(act)
        onBlanksAsked: line => finder.blanksAsked(line)
        onKeepingAsked: line => finder.keepingAsked(line)
        onMessageAsked: words => finder.messageAsked(words)
        onDone: finder.close()
        onReadingAsked: (session, account, conversation, folder) => finder.readingAsked(session, account, conversation, folder)
        onStartAsked: words => finder.startAsked(words)
        onSettingPressed: key => finder.settings.press(key)
        onSettingAsked: key => finder.settings.show(key)
        onCurrentChanged: Qt.callLater(list.reveal)
        onKindChanged: kinds.reveal()
    }
    Connections {
        target: finder.workspace
        enabled: finder.visible

        function onSettingsChanged() {
            Qt.callLater(finder.learn);
        }
    }
    function learn() {
        if (visible)
            library.settings = settings.entries();
    }
    // A press beside it closes it and does nothing else.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onPressed: finder.close()
        onWheel: wheel => wheel.accepted = true
    }
    Rectangle {
        id: card

        readonly property real whole: Math.min(finder.width - (finder.width > 800 ? 40 : 2 * Look.gap), 1040)
        readonly property real tall: Math.min(finder.height - 2 * Look.gap - 8, 640)
        /// How much of the way from the bar it has come.
        property real grown: 1

        objectName: "paletteCard"
        x: finder.barX + ((finder.width - whole) / 2 - finder.barX) * grown
        y: 8
        width: finder.barWidth + (whole - finder.barWidth) * grown
        height: 36 + (tall - 36) * grown
        radius: Look.page
        // It lies over text, which must not shine through.
        color: Look.notice
        border.color: Look.rim
        clip: grown < 1
        Accessible.role: Accessible.Dialog
        Accessible.name: hint.text

        NumberAnimation {
            id: grows

            target: card
            property: "grown"
            from: 0
            to: 1
            duration: 150
            easing.type: Easing.OutCubic
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.ArrowCursor
            acceptedButtons: Qt.AllButtons
            onPressed: finder.takeFocus()
        }
        Item {
            id: content

            anchors.horizontalCenter: parent.horizontalCenter
            y: 1
            width: card.whole - 2
            height: card.tall - 2

            TextInput {
                id: field

                objectName: "wanted"
                x: 22
                width: parent.width - 44
                height: 52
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
                        finder.close();
                        break;
                    case Qt.Key_Return:
                    case Qt.Key_Enter:
                        if (!event.isAutoRepeat)
                            library.take((event.modifiers & Qt.ControlModifier) !== 0);
                        break;
                    case Qt.Key_Delete:
                        if (!(event.modifiers & Qt.ShiftModifier) || !library.forget())
                            return;
                        break;
                    case Qt.Key_S:
                        if (event.modifiers !== Qt.ControlModifier || !library.keep())
                            return;
                        break;
                    case Qt.Key_Up:
                        list.glides.restart();
                        library.step(-1);
                        break;
                    case Qt.Key_Down:
                        list.glides.restart();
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
                        kinds.turn(event.key === Qt.Key_Backtab || (event.modifiers & Qt.ShiftModifier) ? -1 : 1);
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
                anchors.verticalCenter: field.verticalCenter
                visible: field.text === "" && field.preeditText === ""
                horizontalAlignment: Text.AlignLeft
                elide: Text.ElideRight
                color: Look.dim
                font.pixelSize: 19
                text: library.kind === Library.Kind.Sessions ? qsTr("Go to a session or project") : library.kind === Library.Kind.Files ? qsTr("Find a file of the project") : qsTr("Search or run anything")
            }
            Flickable {
                id: kinds

                /// The ground goes over only when somebody turned.
                readonly property Timer turned: Timer {
                    interval: 250
                }

                function turn(by: int) {
                    turned.restart();
                    library.turn(by);
                }
                function reveal() {
                    const one = names.itemAt(library.kind);
                    if (one)
                        contentX = Math.max(0, Math.min(contentWidth - width, Math.max(one.x + one.width - width, Math.min(contentX, one.x))));
                }

                objectName: "kinds"
                x: 12
                y: field.height
                width: parent.width - 24
                height: 38
                contentWidth: Math.max(row.width, width)
                contentHeight: 30
                clip: contentWidth > width
                boundsBehavior: Flickable.StopAtBounds
                acceptedButtons: Qt.NoButton
                Accessible.role: Accessible.PageTabList
                Accessible.name: qsTr("What to look through")

                Rectangle {
                    readonly property Item chosen: names.count > library.kind ? names.itemAt(library.kind) : null

                    x: row.x + (chosen?.x ?? 0)
                    width: chosen?.width ?? 0
                    height: 30
                    radius: Look.control
                    color: Look.buttonHovered

                    Behavior on x {
                        enabled: Look.moves && kinds.turned.running

                        NumberAnimation {
                            duration: 150
                            easing.type: Easing.OutCubic
                        }
                    }
                    Behavior on width {
                        enabled: Look.moves && kinds.turned.running

                        NumberAnimation {
                            duration: 150
                            easing.type: Easing.OutCubic
                        }
                    }
                }
                Row {
                    id: row

                    // The beginning is on the right in Arabic.
                    x: Application.layoutDirection === Qt.RightToLeft ? parent.width - width : 0
                    spacing: 2

                    Repeater {
                        id: names

                        // The buttons stay while their numbers change.
                        model: 7
                        delegate: Ground {
                            id: kind

                            required property int index
                            readonly property var about: library.kinds[index]
                            readonly property bool isCurrent: index === library.kind

                            objectName: "kind"
                            width: words.width + 22
                            height: 30
                            over: overKind.hovered && !isCurrent
                            ink: Look.button
                            Accessible.role: Accessible.PageTab
                            Accessible.name: about.count > 0 ? about.text + ", " + about.count : about.text
                            Accessible.selected: isCurrent
                            Accessible.onPressAction: kind.choose()

                            function choose() {
                                kinds.turned.restart();
                                library.kind = index;
                                finder.takeFocus();
                            }

                            Row {
                                id: words

                                anchors.centerIn: parent
                                spacing: 6

                                Text {
                                    id: name

                                    color: kind.isCurrent ? Look.text : Look.mix(Look.dim, Look.text, kind.share)
                                    font.pixelSize: 15
                                    font.weight: kind.isCurrent ? Font.Medium : Font.Normal
                                    text: kind.about.text
                                }
                                Text {
                                    objectName: "kindCount"
                                    anchors.baseline: name.baseline
                                    visible: kind.about.count > 0
                                    color: Look.dim
                                    font.pixelSize: 14
                                    text: kind.about.count
                                }
                            }
                            Hand {
                                id: overKind
                            }
                            TapHandler {
                                onTapped: kind.choose()
                            }
                        }
                    }
                }
            }
            Text {
                anchors.right: kinds.right
                anchors.rightMargin: 10
                anchors.verticalCenter: kinds.verticalCenter
                anchors.verticalCenterOffset: -4
                visible: kinds.width - row.width > width + 40
                color: Look.dim
                font.pixelSize: 14
                text: finder.workspace.isolated("Tab")
            }
            Rectangle {
                y: field.height + kinds.height
                width: parent.width
                height: 1
                color: Look.button
            }
            Flickable {
                id: list

                /// Where the mouse was last.
                property var mouse: null
                /// The ground goes along with the keys and with the mouse.
                readonly property Timer glides: Timer {
                    interval: 200
                }

                function reveal() {
                    const row = rows.itemAt(library.current);
                    if (!row)
                        return;
                    // The first one brings its heading along.
                    const top = library.current === 0 ? 0 : row.y;
                    if (top < contentY)
                        contentY = top;
                    else if (row.y + row.height + 8 > contentY + height)
                        contentY = row.y + row.height + 8 - height;
                }

                objectName: "foundList"
                anchors.left: parent.left
                y: field.height + kinds.height + 1
                width: finder.wide ? Math.round(parent.width * 0.528) : parent.width
                height: parent.height - y - (finder.wide ? 0 : foot.height)
                contentHeight: all.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                acceptedButtons: Qt.NoButton

                Rectangle {
                    readonly property Item chosen: library.current >= 0 && rows.count > library.current ? rows.itemAt(library.current) : null

                    objectName: "foundGround"
                    x: 8
                    y: chosen ? chosen.y + chosen.height - height : 0
                    width: parent.width - 16
                    height: chosen ? (chosen as Found).body : 0
                    visible: chosen !== null
                    radius: Look.control
                    color: Look.buttonHovered

                    Behavior on y {
                        enabled: Look.moves && list.glides.running

                        NumberAnimation {
                            duration: 110
                            easing.type: Easing.OutCubic
                        }
                    }
                }
                Column {
                    id: all

                    width: parent.width
                    topPadding: 6
                    bottomPadding: 8

                    Repeater {
                        id: rows

                        model: library
                        delegate: Found {}
                    }
                    Text {
                        objectName: library.count === 0 && library.answered && !library.learning ? "nothingFound" : "listNote"
                        x: 20
                        width: parent.width - 40
                        height: visible ? 44 : 0
                        visible: text !== ""
                        horizontalAlignment: Text.AlignLeft
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.Wrap
                        color: Look.dim
                        font.pixelSize: 15
                        text: {
                            if (library.learning)
                                return qsTr("Older conversations are still being read.");
                            if (library.count > 0 || !library.answered)
                                return "";
                            return library.kind === Library.Kind.Files && field.text.trim() === "" ? qsTr("Type a part of its name.") : qsTr("Nothing fits.");
                        }
                    }
                }
                Timer {
                    id: rests

                    property int row: -1

                    // A mouse on its way to the buttons crosses other rows.
                    interval: 90
                    onTriggered: {
                        list.glides.restart();
                        library.current = row;
                    }
                }
            }
            Rectangle {
                x: finder.wide ? (list.x > 0 ? list.x - 1 : list.width) : 0
                y: list.y
                width: 1
                height: parent.height - y
                visible: finder.wide
                color: Look.button
            }
            FoundPreview {
                id: preview

                workspace: finder.workspace
                library: library
                searching: finder.visible
                onPicked: (key, value) => {
                    finder.settings.pick(key, value);
                    finder.takeFocus();
                }

                anchors.right: parent.right
                y: list.y
                width: parent.width - list.width - 1
                height: parent.height - y - foot.height
                visible: finder.wide
            }
            // What can be done with it, each with its key.
            Item {
                id: foot

                readonly property var deeds: library.preview.deeds ?? []

                anchors.right: parent.right
                anchors.bottom: parent.bottom
                width: finder.wide ? preview.width : parent.width
                height: deeds.length > 0 ? buttons.height + 20 : 0

                Rectangle {
                    width: parent.width
                    height: 1
                    visible: foot.deeds.length > 0
                    color: Look.button
                }
                Flow {
                    id: buttons

                    x: 12
                    y: 11
                    width: parent.width - 24
                    spacing: 6

                    Repeater {
                        model: foot.deeds
                        delegate: Choice {
                            required property int index
                            required property var modelData

                            objectName: "deed"
                            implicitHeight: 32
                            focusPolicy: Qt.NoFocus
                            strong: index === 0
                            font.pixelSize: 15
                            text: modelData.text
                            keys: finder.workspace.isolated(modelData.keys)
                            onClicked: library.act(modelData.deed)
                        }
                    }
                }
            }
        }
    }

    component Fact: Text {
        anchors.verticalCenter: parent?.verticalCenter
        visible: text !== ""
        elide: Text.ElideRight
        textFormat: Text.PlainText
        color: Look.dim
        font.pixelSize: 14
    }

    /// Something that fits.
    component Found: Item {
        id: found

        required property int index
        required property int group
        required property string heading
        required property string title
        required property string line
        required property string note
        required property string place
        required property string when
        required property string keys
        required property int state_
        required property string assistant
        required property bool onServer
        required property bool isCode
        required property bool failed
        readonly property bool isCurrent: index === library.current
        /// Without a preview it says itself why it fits.
        readonly property bool twoLines: line !== "" && !finder.wide && group !== Library.Group.Files
        readonly property real body: twoLines ? 60 : 38
        readonly property bool hasSign: state_ >= 0 || assistant !== "" || group === Library.Group.Commands || group === Library.Group.Servers

        objectName: "found"
        width: parent?.width ?? 0
        height: (heading ? 32 : 0) + body
        Accessible.role: Accessible.ListItem
        Accessible.name: title.replace(/<[^>]*>/g, "")
        Accessible.selected: isCurrent
        Accessible.onPressAction: take()

        function take() {
            rests.stop();
            library.current = index;
            library.take();
        }

        Text {
            objectName: "foundHeading"
            visible: found.heading !== ""
            x: 20
            width: parent.width - 40
            height: 32
            verticalAlignment: Text.AlignBottom
            bottomPadding: 5
            horizontalAlignment: Text.AlignLeft
            color: Look.dim
            font.pixelSize: 14
            text: found.heading
        }
        Ground {
            id: ground

            anchors.bottom: parent.bottom
            x: 8
            width: parent.width - 16
            height: found.body
            over: overRow.hovered && !found.isCurrent
            ink: Look.button
            light: 0.6

            Hand {
                id: overRow

                // Only a mouse that moves chooses. One that rests where a row
                // appears does not.
                onPointChanged: if (hovered && list.mouse !== point.scenePosition) {
                    if (list.mouse && !found.isCurrent) {
                        if (rests.row !== found.index || !rests.running) {
                            rests.row = found.index;
                            rests.restart();
                        }
                    }
                    list.mouse = point.scenePosition;
                }
                onHoveredChanged: if (!hovered && rests.row === found.index)
                    rests.stop()
            }
            TapHandler {
                onTapped: found.take()
            }
            AssistantIcon {
                id: sign

                objectName: "foundIcon"
                anchors.left: parent.left
                anchors.leftMargin: 12
                anchors.verticalCenter: name.verticalCenter
                width: 20
                height: 20
                visible: found.hasSign
                assistant: found.assistant
                onServer: found.onServer
                // In colour as in the sidebar: what works, waits or has something new.
                rests: found.group === Library.Group.Talks || (found.state_ >= 0 && found.state_ !== Workspace.State.Working
                                                               && found.state_ !== Workspace.State.NeedsYou && !(found.state_ === Workspace.State.Finished && found.note !== ""))
            }
            Text {
                id: name

                objectName: "foundTitle"
                anchors.left: sign.right
                anchors.leftMargin: 10
                y: found.twoLines ? 6 : (parent.height - height) / 2
                width: Math.min(implicitWidth, Math.max(0, parent.width - 42 - 12 - facts.width - 16))
                elide: Text.ElideRight
                maximumLineCount: 1
                // Every letter that could act was made safe.
                textFormat: Text.StyledText
                color: Look.text
                font.family: found.isCode ? "IBM Plex Mono" : Application.font.family
                font.pixelSize: found.isCode ? 15 : 16
                text: found.title
            }
            Text {
                objectName: "foundLine"
                anchors.left: name.left
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 6
                width: Math.min(implicitWidth, parent.width - 54)
                visible: found.twoLines
                elide: Text.ElideRight
                maximumLineCount: 1
                textFormat: Text.StyledText
                color: Look.dim
                font.pixelSize: 15
                text: found.line
            }
            // Where, how it stands, and when.
            Row {
                id: facts

                anchors.right: parent.right
                anchors.rightMargin: 12
                anchors.verticalCenter: name.verticalCenter
                spacing: 12

                Fact {
                    objectName: "foundDetail"
                    width: Math.min(implicitWidth, ground.width * 0.24)
                    elide: found.group === Library.Group.Files ? Text.ElideLeft : Text.ElideRight
                    text: found.place
                }
                Fact {
                    objectName: "foundKeys"
                    text: found.keys ? finder.workspace.isolated(found.keys) : ""
                }
                Fact {
                    objectName: "foundNote"
                    color: found.failed ? Look.failed : found.state_ >= 0 ? Look.ofState(found.state_, false) : Look.dim
                    font.weight: found.state_ === Workspace.State.NeedsYou ? Font.DemiBold : Font.Normal
                    text: found.note
                }
                StateSign {
                    anchors.verticalCenter: parent.verticalCenter
                    width: 14
                    height: 14
                    scale: 14 / 17
                    visible: found.state_ === Workspace.State.Working
                    state_: found.state_
                    colour: Look.ofState(found.state_, false)
                }
                Fact {
                    objectName: "foundWhen"
                    text: found.when
                }
            }
        }
    }
}
