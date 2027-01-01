pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import QtQuick.Templates as T
import Seaglass

/// The AIs that were called in a conversation, beside its session: a list of the
/// calls, and what was said in each of them.
FocusScope {
    id: panel

    required property Workspace workspace
    /// There is room for both. Without it, the panel lies over the session.
    required property bool beside
    required property bool blurred
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// The keyboard was here last, not in a session.
    property bool chosen: false
    readonly property bool hasKeyboard: visible && activeFocus
    /// The text in which something was chosen last.
    property PassageView selected: null
    /// Where the link under the mouse leads, or empty.
    property string pointed
    /// The session it belongs to.
    readonly property alias host: calls.host

    /// The keyboard is free.
    signal finished
    /// A link leads to a Markdown file.
    signal pageWanted(url file)

    /// Opens it, or gives it the keyboard, or closes it when it has that.
    function toggle() {
        if (visible && hasKeyboard)
            close();
        else if (visible && calls.session === 0)
            takeFocus();
        else
            toggleFor(workspace.focused);
    }
    /// The same for a session. When it shows the calls of another one, it turns to
    /// this one.
    function toggleFor(session: int) {
        const belongs = visible && calls.session === session;
        if (belongs && hasKeyboard)
            close();
        else if (belongs || openFor(session))
            takeFocus();
        else
            workspace.advise(qsTr("There are no calls to show. Claude Code has not run in this session yet."));
    }
    /// Lists the calls of a session.
    function showFor(session: int) {
        if (openFor(session))
            takeFocus();
    }
    /// A session in a window of its own has no room beside it, so its calls stand
    /// beside the one in this window.
    function openFor(session: int): bool {
        return calls.openFor(session, workspace.apart.indexOf(session) >= 0 ? workspace.focused : session);
    }
    /// Lists those of a conversation that is not open.
    function showTalk(account: string, conversation: string) {
        calls.openTalk(workspace.focused, account, conversation);
        takeFocus();
    }
    function close() {
        if (!calls.open)
            return;
        chosen = false;
        calls.close();
        finished();
    }
    function copy() {
        selected?.copy();
    }
    function takeFocus() {
        chosen = true;
        if (calls.asked !== "")
            question.takeFocus();
        else
            (calls.inTalk ? talk : list).forceActiveFocus();
    }
    /// What is chosen in one text is chosen nowhere else.
    function choose(text: PassageView) {
        if (selected && selected !== text)
            selected.deselect();
        selected = text;
    }

    objectName: "calls"
    // It belongs to its session and goes out of sight with it.
    visible: calls.open && (calls.host === 0 || (beside ? workspace.shown.indexOf(calls.host) >= 0 : workspace.focused === calls.host))
    onActiveFocusChanged: if (activeFocus)
        chosen = true
    onVisibleChanged: if (visible && !beside)
        takeFocus()
    // Nobody should type into a session that is covered.
    onBesideChanged: if (visible && !beside)
        takeFocus()

    LayoutMirroring.enabled: fromRight
    LayoutMirroring.childrenInherit: true
    // One step back, wherever the keyboard is in it.
    Keys.onEscapePressed: if (!calls.back())
        close()

    Calls {
        id: calls

        workspace: panel.workspace
        watched: panel.visible
        onTurned: {
            panel.selected = null;
            panel.pointed = "";
            talk.begin();
            if (open && panel.chosen)
                panel.takeFocus();
        }
        onAskedChanged: if (asked !== "")
            question.takeFocus()
        else if (panel.chosen)
            panel.takeFocus()
        onPageWanted: file => panel.pageWanted(file)
    }

    /// A button with words in the head.
    component Word: T.Button {
        id: word

        property string mark
        property bool rests: true
        property string sign
        /// It is the one that is chosen.
        property bool chosen: false

        implicitWidth: parts.implicitWidth + 18
        implicitHeight: 30
        focusPolicy: Qt.TabFocus
        Accessible.name: text
        Keys.onReturnPressed: click()
        Keys.onEnterPressed: click()
        background: Ground {
            id: wordGround

            over: word.hovered
            down: word.pressed
            rest: word.chosen ? 1 : 0
            ink: Look.button
            border.width: word.visualFocus ? 2 : 0
            border.color: Look.focus
        }

        Hand {}
        contentItem: Item {
            Row {
                id: parts

                anchors.centerIn: parent
                spacing: 7

                Shape {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: word.sign !== ""
                    width: visible ? 7 : 0
                    height: 12
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        strokeColor: wordText.color
                        strokeWidth: 1.5
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin
                        PathSvg {
                            path: word.sign
                        }
                    }
                }
                AssistantIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: word.mark !== ""
                    width: visible ? 16 : 0
                    height: 16
                    assistant: word.mark
                    rests: word.rests
                }
                Text {
                    id: wordText

                    textFormat: Text.PlainText
                    color: Look.mix(Look.dim, Look.text, wordGround.share)
                    font.pixelSize: 14
                    text: word.text
                }
            }
        }
    }

    FontMetrics {
        id: letters

        font.family: heading.font.family
        font.pixelSize: 14
    }
    Rectangle {
        id: ground

        anchors.fill: parent
        radius: Look.page
        color: Look.glass(Look.session, Look.sessionSolid, panel.blurred)
        border.color: panel.hasKeyboard ? Look.focus : Look.edge
        Accessible.role: Accessible.Pane
        Accessible.name: qsTr("Calls")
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

        anchors.top: parent.top
        anchors.topMargin: 8
        anchors.left: parent.left
        anchors.leftMargin: 10
        anchors.right: parent.right
        anchors.rightMargin: 10
        height: 34
        spacing: 2

        Text {
            id: heading

            objectName: "callsHeading"
            visible: !calls.inTalk
            Layout.leftMargin: 8
            Layout.rightMargin: 8
            color: Look.text
            font.pixelSize: 15
            font.weight: Font.DemiBold
            text: qsTr("Calls")
        }
        Repeater {
            id: picks

            /// There is room for the names beside the marks.
            readonly property bool named: {
                const names = calls.counts.reduce((all, count) => all + letters.advanceWidth(count.name + " " + count.all) + 43, 0);
                return head.width >= names + heading.implicitWidth + letters.advanceWidth(qsTr("All %1").arg(calls.all)) + 76;
            }

            // With one program there is nothing to choose.
            model: calls.inTalk || calls.counts.length < 2 ? [] : [null, ...calls.counts]
            delegate: Word {
                required property var modelData

                objectName: "callsPick"
                mark: modelData?.assistant ?? ""
                rests: (modelData?.running ?? 0) === 0
                chosen: calls.only === mark
                text: !modelData ? qsTr("All %1").arg(calls.all) : picks.named ? modelData.name + " " + modelData.all : modelData.all
                Accessible.name: modelData?.words ?? text
                Accessible.checkable: true
                Accessible.checked: chosen
                onClicked: calls.only = mark
            }
        }
        Word {
            objectName: "callsBack"
            visible: calls.inTalk
            sign: panel.fromRight ? "M1 1l5 5l-5 5" : "M6 1l-5 5l5 5"
            text: calls.before
            Accessible.name: qsTr("Back to: %1").arg(text)
            onClicked: calls.back()
        }
        AssistantIcon {
            visible: calls.inTalk
            Layout.leftMargin: 6
            Layout.preferredWidth: 18
            Layout.preferredHeight: 18
            assistant: calls.call.assistant
            rests: calls.call.state_ !== Workspace.State.Working
        }
        Text {
            objectName: "callHeading"
            visible: calls.inTalk
            Layout.fillWidth: true
            Layout.leftMargin: 6
            elide: Text.ElideRight
            maximumLineCount: 1
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 15
            font.weight: Font.DemiBold
            text: calls.call.title
        }
        Text {
            objectName: "callLength"
            visible: calls.inTalk
            Layout.leftMargin: 8
            Layout.rightMargin: 8
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 14
            text: calls.call.time
        }
        Item {
            visible: calls.inTalk
            Layout.preferredWidth: 15
            Layout.preferredHeight: 15
            Layout.rightMargin: 6

            StateSign {
                objectName: "callState"
                anchors.centerIn: parent
                scale: 15 / width
                state_: calls.call.state_
                colour: Look.ofState(calls.call.state_, false)
            }
        }
        Item {
            visible: !calls.inTalk
            Layout.fillWidth: true
        }
        IconButton {
            objectName: "closeCalls"
            sign: "M3 3l8 8M11 3l-8 8"
            text: qsTr("Close the calls")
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
    ListView {
        id: list

        objectName: "callsList"
        visible: !calls.inTalk
        anchors.top: head.bottom
        anchors.topMargin: 7
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 8
        x: 8
        width: parent.width - 16
        topMargin: 6
        clip: true
        focus: true
        boundsBehavior: Flickable.StopAtBounds
        // The mouse presses, it does not drag.
        acceptedButtons: Qt.NoButton
        keyNavigationEnabled: true
        highlightMoveDuration: Look.moves ? 110 : 0
        highlightResizeDuration: 0
        model: calls.list
        onCountChanged: if (currentIndex < 0 && count > 0)
            currentIndex = 0
        KeyNavigation.tab: picks.count > 0 ? picks.itemAt(0) : null
        Accessible.role: Accessible.List
        Accessible.name: qsTr("Calls")
        Keys.onPressed: event => {
            if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter || event.key === Qt.Key_Space) && !event.isAutoRepeat)
                calls.press(currentIndex);
            else if (event.key === Qt.Key_Home)
                currentIndex = 0;
            else if (event.key === Qt.Key_End)
                currentIndex = count - 1;
            else
                return;
            event.accepted = true;
        }
        delegate: Item {
            id: entry

            required property int index
            required property callLine line
            readonly property bool current: list.activeFocus && ListView.isCurrentItem

            function press() {
                list.currentIndex = index;
                calls.press(index);
            }

            width: ListView.view.width
            height: what.height

            Loader {
                id: what

                width: parent.width
                sourceComponent: entry.line.kind === CallLines.Kind.Group ? message : call
            }
            Component {
                id: message

                Item {
                    objectName: "callGroup"
                    implicitHeight: 40
                    Accessible.role: Accessible.Button
                    Accessible.name: [entry.line.title, entry.line.text, entry.line.time].join(", ")
                    Accessible.onPressAction: entry.press()

                    Ground {
                        id: groupGround

                        anchors.fill: parent
                        over: overGroup.hovered
                        rest: entry.current ? 1 : 0
                        ink: Look.button
                    }
                    FoldSign {
                        id: fold

                        anchors.left: parent.left
                        anchors.leftMargin: 14
                        anchors.verticalCenter: parent.verticalCenter
                        open: entry.line.open
                        fromRight: panel.fromRight
                    }
                    Text {
                        objectName: "callGroupTitle"
                        anchors.left: fold.right
                        anchors.leftMargin: 14
                        anchors.right: many.left
                        anchors.rightMargin: 12
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        maximumLineCount: 1
                        horizontalAlignment: Text.AlignLeft
                        textFormat: Text.PlainText
                        color: when.color
                        font.pixelSize: 14
                        text: entry.line.title
                    }
                    Text {
                        id: many

                        objectName: "callGroupCount"
                        anchors.right: when.left
                        anchors.rightMargin: text !== "" ? 12 : 0
                        anchors.verticalCenter: parent.verticalCenter
                        color: when.color
                        font.pixelSize: 14
                        // Those that are open are in sight.
                        text: entry.line.open ? "" : entry.line.text
                    }
                    Text {
                        id: when

                        anchors.right: parent.right
                        anchors.rightMargin: 10
                        anchors.verticalCenter: parent.verticalCenter
                        color: Look.mix(Look.dim, Look.text, groupGround.share)
                        font.pixelSize: 14
                        text: entry.line.time
                    }
                    Hand {
                        id: overGroup
                    }
                    TapHandler {
                        onTapped: entry.press()
                    }
                }
            }
            Component {
                id: call

                CallRow {
                    line: entry.line
                    current: entry.current
                    onPressed: entry.press()
                }
            }
        }
        T.ScrollBar.vertical: Bar {
            page: list
        }
    }
    ListView {
        id: talk

        /// It stays at the end while more comes, until the person scrolls up.
        property bool follows: false
        /// The lowest line in sight, or -1 in the space after the last one. Lines
        /// also move when one above them unfolds.
        readonly property int lowest: count > 0 && contentHeight > 0 ? indexAt(20, contentY + height - 48) : -1

        /// Something else is shown.
        function begin() {
            follows = calls.inTalk && calls.call.state_ === Workspace.State.Working;
            positionViewAtBeginning();
        }
        function scroll(by: real) {
            const end = originY + Math.max(0, contentHeight - height);
            contentY = Math.max(originY, Math.min(contentY + by, end));
            follows = contentY >= end - 1;
        }
        function toEnd() {
            follows = true;
            positionViewAtEnd();
        }

        objectName: "callTalk"
        visible: calls.inTalk
        anchors.top: head.bottom
        anchors.topMargin: 7
        anchors.bottom: foot.top
        x: 1
        width: parent.width - 2
        header: Item {
            width: 1
            height: 12
        }
        footer: Item {
            width: 1
            height: 12
        }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        acceptedButtons: Qt.NoButton
        keyNavigationEnabled: false
        currentIndex: -1
        // What stands further away has a guessed height.
        cacheBuffer: 1200
        model: calls.talk
        Accessible.role: Accessible.Pane
        Accessible.name: calls.call.title
        onMovementStarted: follows = false
        onMovementEnded: follows = atYEnd
        onContentHeightChanged: if (follows)
            endSoon.restart()
        onHeightChanged: if (follows)
            endSoon.restart()
        Keys.onPressed: event => {
            if (event.key === (panel.fromRight ? Qt.Key_Right : Qt.Key_Left) && event.modifiers & Qt.AltModifier) {
                calls.back();
            } else if (event.matches(StandardKey.Copy)) {
                panel.copy();
            } else if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) {
                return;
            } else if (event.key === Qt.Key_Up) {
                scroll(-60);
            } else if (event.key === Qt.Key_Down) {
                scroll(60);
            } else if (event.key === Qt.Key_PageUp || (event.key === Qt.Key_Space && event.modifiers & Qt.ShiftModifier)) {
                scroll(40 - height);
            } else if (event.key === Qt.Key_PageDown || event.key === Qt.Key_Space) {
                scroll(height - 40);
            } else if (event.key === Qt.Key_Home) {
                follows = false;
                positionViewAtBeginning();
            } else if (event.key === Qt.Key_End) {
                toEnd();
            } else {
                return;
            }
            event.accepted = true;
        }

        Timer {
            id: endSoon

            interval: 0
            onTriggered: if (talk.follows)
                talk.positionViewAtEnd()
        }
        delegate: Item {
            id: piece

            required property int index
            required property callLine line

            /// The keyboard came here.
            function appear() {
                talk.follows = false;
                talk.positionViewAtIndex(index, ListView.Contain);
            }

            width: ListView.view.width
            height: told.height

            Loader {
                id: told

                x: 20
                width: parent.width - 40
                sourceComponent: {
                    switch (piece.line.kind) {
                    case CallLines.Kind.Call:
                        return own;
                    case CallLines.Kind.Who:
                        return who;
                    case CallLines.Kind.Asked:
                        return asked;
                    case CallLines.Kind.Answer:
                        return reply;
                    case CallLines.Kind.Steps:
                        return steps;
                    case CallLines.Kind.Now:
                        return now;
                    case CallLines.Kind.Ended:
                        return ended;
                    default:
                        return said;
                    }
                }
            }
            Component {
                id: own

                Item {
                    implicitHeight: 68

                    CallRow {
                        x: -10
                        y: 6
                        width: parent.width + 20
                        height: 56
                        line: piece.line
                        activeFocusOnTab: true
                        onActiveFocusChanged: if (activeFocus)
                            piece.appear()
                        Keys.onReturnPressed: pressed()
                        Keys.onEnterPressed: pressed()
                        onPressed: calls.press(piece.index)
                    }
                }
            }
            Component {
                id: who

                Speaker {
                    mark: piece.line.assistant
                    words: piece.line.name
                }
            }
            Component {
                id: asked

                Column {
                    readonly property bool whole: piece.line.open

                    Speaker {
                        width: parent.width
                        mark: piece.line.assistant
                        words: piece.line.title
                    }
                    Rectangle {
                        objectName: "callQuestion"
                        x: -10
                        width: parent.width + 20
                        height: questionText.height + 20 + (all.visible ? all.height : 0)
                        radius: Look.control
                        color: Look.button

                        PassageView {
                            id: questionText

                            objectName: "callQuestionText"
                            x: 10
                            y: 10
                            width: parent.width - 20
                            workspace: panel.workspace
                            markdown: piece.line.text
                            brief: !piece.line.open
                            code: Look.buttonHovered
                            onChoosing: panel.choose(questionText)
                            onPointedAddressChanged: panel.pointed = pointedAddress
                            onFollowed: (address, text) => calls.follow(address, text)
                        }
                        Word {
                            id: all

                            objectName: "callQuestionAll"
                            anchors.left: parent.left
                            anchors.leftMargin: 1
                            anchors.top: questionText.bottom
                            anchors.topMargin: 4
                            visible: questionText.isLong
                            chosen: true
                            text: piece.line.open ? qsTr("Show less") : qsTr("Show all of it")
                            onVisualFocusChanged: if (visualFocus)
                                piece.appear()
                            onClicked: calls.press(piece.index)
                        }
                    }
                }
            }
            Component {
                id: said

                Item {
                    implicitHeight: words.height + 16

                    PassageView {
                        id: words

                        objectName: "callSaid"
                        y: 8
                        width: parent.width
                        workspace: panel.workspace
                        markdown: piece.line.text
                        onChoosing: panel.choose(words)
                        onPointedAddressChanged: panel.pointed = pointedAddress
                        onFollowed: (address, text) => calls.follow(address, text)
                    }
                }
            }
            Component {
                id: reply

                Column {
                    Speaker {
                        width: parent.width
                        mark: piece.line.assistant
                        words: piece.line.title
                    }
                    PassageView {
                        id: answer

                        objectName: "callAnswer"
                        width: parent.width
                        workspace: panel.workspace
                        markdown: piece.line.text
                        onChoosing: panel.choose(answer)
                        onPointedAddressChanged: panel.pointed = pointedAddress
                        onFollowed: (address, text) => calls.follow(address, text)
                    }
                    Item {
                        width: 1
                        height: 8
                    }
                }
            }
            Component {
                id: steps

                Column {
                    Item {
                        objectName: "callSteps"
                        readonly property bool opens: piece.line.details.length > 0

                        x: -10
                        width: parent.width + 20
                        height: 30
                        activeFocusOnTab: opens
                        Accessible.role: opens ? Accessible.Button : Accessible.StaticText
                        Accessible.name: [piece.line.title, piece.line.text].filter(part => part !== "").join(", ")
                        Accessible.onPressAction: calls.press(piece.index)
                        onActiveFocusChanged: if (activeFocus)
                            piece.appear()
                        Keys.onReturnPressed: calls.press(piece.index)
                        Keys.onEnterPressed: calls.press(piece.index)

                        Ground {
                            id: stepGround

                            anchors.fill: parent
                            over: parent.opens && overStep.hovered
                            ink: Look.button
                            border.width: parent.activeFocus ? 2 : 0
                            border.color: Look.focus
                        }
                        FoldSign {
                            id: stepFold

                            anchors.left: parent.left
                            anchors.leftMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            visible: parent.opens
                            open: piece.line.open
                            fromRight: panel.fromRight
                        }
                        Text {
                            id: stepWords

                            objectName: "callStepsWords"
                            anchors.left: stepFold.right
                            anchors.leftMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            color: Look.mix(Look.dim, Look.text, stepGround.share)
                            font.pixelSize: 15
                            text: piece.line.title
                        }
                        Text {
                            objectName: "callStepsFailed"
                            anchors.left: stepWords.right
                            anchors.leftMargin: 14
                            anchors.verticalCenter: parent.verticalCenter
                            color: Look.failed
                            font.pixelSize: 14
                            text: piece.line.text
                        }
                        HoverHandler {
                            id: overStep

                            cursorShape: parent.opens ? Qt.PointingHandCursor : Qt.ArrowCursor
                        }
                        TapHandler {
                            enabled: parent.opens
                            onTapped: calls.press(piece.index)
                        }
                    }
                    Text {
                        objectName: "callDetails"
                        // Commands and names of files are read from the left.
                        LayoutMirroring.enabled: false
                        x: panel.fromRight ? 0 : 20
                        width: parent.width - 20
                        visible: piece.line.open
                        bottomPadding: 6
                        wrapMode: Text.Wrap
                        horizontalAlignment: Text.AlignLeft
                        textFormat: Text.PlainText
                        color: Look.dim
                        font: panel.workspace.codeFont
                        lineHeight: 1.3
                        text: visible ? piece.line.details.map(detail => "\u200e" + detail).join("\n") : ""
                    }
                }
            }
            Component {
                id: now

                Item {
                    objectName: "callNow"
                    implicitHeight: 38
                    Accessible.role: Accessible.StaticText
                    Accessible.name: piece.line.title

                    Item {
                        id: nowSign

                        anchors.left: parent.left
                        anchors.verticalCenter: parent.verticalCenter
                        width: 15
                        height: 15

                        StateSign {
                            anchors.centerIn: parent
                            scale: 15 / width
                            state_: piece.line.state_
                            colour: Look.ofState(piece.line.state_, false)
                        }
                    }
                    Text {
                        objectName: "callNowWords"
                        anchors.left: nowSign.right
                        anchors.leftMargin: 10
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        maximumLineCount: 1
                        horizontalAlignment: Text.AlignLeft
                        textFormat: Text.PlainText
                        color: Look.text
                        font.pixelSize: 15
                        text: piece.line.title
                    }
                }
            }
            Component {
                id: ended

                Column {
                    topPadding: 10
                    bottomPadding: 8
                    spacing: 4

                    Text {
                        objectName: "callEnded"
                        width: parent.width
                        wrapMode: Text.Wrap
                        horizontalAlignment: Text.AlignLeft
                        color: Look.failed
                        font.pixelSize: 15
                        text: piece.line.title
                    }
                    Text {
                        objectName: "callTrouble"
                        width: parent.width
                        visible: text !== ""
                        wrapMode: Text.Wrap
                        horizontalAlignment: Text.AlignLeft
                        textFormat: Text.PlainText
                        color: Look.dim
                        font.pixelSize: 15
                        text: piece.line.text
                    }
                }
            }
        }
        T.ScrollBar.vertical: Bar {
            page: talk
            onPressedChanged: talk.follows = !pressed && talk.atYEnd
        }
    }
    /// Who speaks from here on.
    component Speaker: Item {
        property alias mark: speakerIcon.assistant
        property alias words: speakerWords.text

        objectName: "callSpeaker"
        implicitHeight: 40

        AssistantIcon {
            id: speakerIcon

            anchors.left: parent.left
            y: 15
            // The person has no mark.
            visible: assistant !== ""
            width: visible ? 16 : 0
            height: 16
            assistant: ""
        }
        Text {
            id: speakerWords

            objectName: "callSpeakerWords"
            anchors.left: speakerIcon.right
            anchors.leftMargin: speakerIcon.visible ? 8 : 0
            anchors.verticalCenter: speakerIcon.verticalCenter
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 14
        }
    }
    /// Shows the place, and moves it.
    component Bar: T.ScrollBar {
        required property ListView page

        parent: panel
        x: panel.fromRight ? 4 : panel.width - width - 4
        y: page.y
        height: page.height
        visible: page.visible && page.contentHeight > page.height + 1
        implicitWidth: 6
        minimumSize: 0.06
        contentItem: Rectangle {
            implicitWidth: 6
            radius: 3
            color: Look.dim
        }
    }
    Choice {
        objectName: "callEnd"
        readonly property bool runs: calls.call.state_ === Workspace.State.Working

        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: foot.top
        anchors.bottomMargin: 10
        visible: calls.inTalk && !question.visible && (runs ? !talk.follows && !talk.atYEnd : talk.lowest >= 0 && talk.lowest < calls.outcome)
        focusPolicy: Qt.NoFocus
        text: runs ? qsTr("To the end") : qsTr("To the answer")
        onClicked: {
            if (runs)
                talk.toEnd();
            else
                talk.positionViewAtIndex(calls.outcome, ListView.Beginning);
        }
    }
    Item {
        id: foot

        anchors.bottom: parent.bottom
        x: 1
        width: parent.width - 2
        height: visible ? Math.max(goOn.visible ? goOn.height : 0, footWords.implicitHeight) + 20 : 8
        visible: calls.foot !== ""

        Rectangle {
            width: parent.width
            height: 1
            color: Look.button
        }
        Text {
            id: footWords

            objectName: "callFoot"
            anchors.left: parent.left
            anchors.leftMargin: 19
            anchors.right: goOn.visible ? goOn.left : parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 14
            text: calls.foot
        }
        Choice {
            id: goOn

            objectName: "callGoOn"
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: parent.verticalCenter
            visible: text !== ""
            around: 24
            implicitHeight: 32
            focusPolicy: Qt.TabFocus
            text: calls.goesOn
            KeyNavigation.tab: talk
            onClicked: calls.goOn()
        }
    }
    Text {
        objectName: "callsNote"
        anchors.centerIn: parent
        width: Math.min(parent.width - 64, 420)
        visible: text !== ""
        wrapMode: Text.Wrap
        horizontalAlignment: Text.AlignHCenter
        textFormat: Text.PlainText
        color: Look.dim
        text: calls.note
    }
    // Where a link leads, before anybody follows it.
    Rectangle {
        anchors.bottom: foot.top
        anchors.bottomMargin: 6
        x: panel.fromRight ? parent.width - width - 12 : 12
        visible: pointed.text !== "" && !question.visible
        width: pointed.width + 20
        height: pointed.height + 10
        radius: Look.control
        color: Look.notice
        border.color: Look.edge

        Text {
            id: pointed

            objectName: "linkAddress"
            LayoutMirroring.enabled: false
            anchors.centerIn: parent
            width: Math.min(implicitWidth, panel.width - 44)
            elide: Text.ElideMiddle
            horizontalAlignment: Text.AlignLeft
            textFormat: Text.PlainText
            color: Look.dim
            font.family: "IBM Plex Mono"
            font.pixelSize: 14
            text: panel.pointed
        }
    }
    LinkQuestion {
        id: question

        address: calls.asked
        onAnswered: opens => calls.answer(opens)
    }
}
