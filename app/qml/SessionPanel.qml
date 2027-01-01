import QtQuick
import QtQuick.Shapes
import Seaglass

/// One session: what it is, how it stands, and its terminal.
Rectangle {
    id: panel

    required property Workspace workspace
    required property Glass glass
    // From the list of sessions.
    required property int itemId
    required property string title
    required property string projectName
    required property int projectColour
    required property int progress
    required property bool progressFailed
    required property string branch
    required property bool onServer
    required property int state_
    required property string word
    required property bool offersProject
    required property bool claude
    /// An AI is in it whose conversations can be read.
    required property bool talks
    /// The AI in it, by the command that starts it, or empty.
    required property string assistant
    required property string assistantName
    required property string profile
    required property string account
    required property int full
    /// The AIs that were called in it, see `CallCount`.
    required property var calls
    /// Something happened here while the person was away.
    required property bool away
    readonly property bool isFocused: workspace.focused === itemId
    /// It is in a window of its own.
    property bool apart: false
    /// Its upper edge moves the window.
    property bool moves: apart
    readonly property bool alone: apart || workspace.shown.length === 1
    readonly property alias view: view
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// What the writing box takes from the lower edge.
    readonly property real raised: guide.height + (writing.visible ? writing.height + 14 : commands.visible ? commands.height + 14 : 0)
    /// The same with the search, while that is down there.
    readonly property real lifted: raised + (find.visible && find.hides ? find.height + 14 : 0)

    signal closeRequested
    /// Somebody new wants to begin with Claude Code.
    signal claudeWanted
    /// The person looks for words everywhere.
    signal everywhereRequested(string words)
    /// The person goes to what was found in another session.
    signal elsewhereRequested(int session, string words, bool pattern)
    /// The person wants all of the text in a file.
    signal saveRequested(TerminalView view)
    /// The person wants to see what changed in the files, or not any more.
    signal changesRequested
    /// The person wants to see who was called here, or not any more.
    signal callsRequested
    /// The person wants to read the last reply as a page.
    signal readingWanted
    signal helpRequested(TerminalView view, bool claude)
    /// The person wants to read a file as a page.
    signal pageRequested(url file)
    /// The person wants to read the reply to a message of theirs.
    signal placeWanted(real place)

    /// Lists what the person asked here, or puts the list away.
    function toggleMessages() {
        if (talks)
            messages.toggle();
        else
            workspace.advise(workspace.whyNoTalk(itemId));
    }
    function findHere(words: string, pattern: bool) {
        find.openWith(words, pattern);
    }
    function takeFocus() {
        // Its search and its writing box are parts of a session.
        if (find.hasKeyboard || writing.hasKeyboard || messages.hasKeyboard || folded.hasKeyboard || commands.hasKeyboard)
            return;
        if (folded.visible)
            folded.takeFocus();
        else if (writing.chosen)
            writing.takeFocus();
        else if (commands.wanted)
            commands.takeFocus();
        else
            view.forceActiveFocus();
    }

    Connections {
        target: panel.workspace

        function onSaid(session, words) {
            if (session === panel.itemId)
                toast.say(qsTr("A program says: %1").arg(panel.workspace.isolated(words)), 8000);
        }
        function onTipped(words) {
            if (panel.workspace.focused === panel.itemId)
                toast.say(words, 7000);
        }
    }

    readonly property string noBox: qsTr("The writing box is for sessions with Claude Code, Codex or Antigravity.")
    /// Puts words into the message to the AI. Returns whether it could.
    function write(words: string): bool {
        if (talks)
            return writing.add(words);
        workspace.advise(noBox);
        return false;
    }

    /// Those of the account that is in use here, if they are known.
    readonly property var limits: talks ? workspace.limits.find(limits => limits.assistant === assistant && limits.account === account) ?? null : null
    /// The sidebar tells them all the time. Here they come when they are nearly used
    /// up, or when nobody else tells them.
    readonly property bool tellsLimits: limits !== null && width >= 860 && (workspace.sidebarHidden || apart || Math.max(limits.session, limits.week) >= 75)
    /// How the AI is called in a sentence.
    readonly property string speaker: claude ? "Claude" : assistantName
    /// There is room for the buttons. Otherwise the menu has them.
    readonly property bool wide: width >= 640

    // It was opened with words for Claude, which wait in the writing box.
    onClaudeChanged: if (claude && workspace.beganWithWords(itemId))
        writing.open()
    onTalksChanged: if (!talks)
        messages.close()

    Tally {
        id: tally

        workspace: panel.workspace
        session: panel.itemId
        active: panel.talks && panel.visible && panel.Window.active
        busy: panel.state_ === Workspace.State.Working
    }

    /// How much of something is used. The number comes when it matters, and all
    /// of it when the mouse is there.
    component Meter: Row {
        id: meter

        required property int used
        required property string label
        /// The number is always there.
        property bool counts: false
        property bool draws: true
        readonly property color ink: used >= 95 ? Look.failed : used >= 80 ? Look.text : Look.dim

        anchors.verticalCenter: parent.verticalCenter
        visible: used >= 0
        spacing: 8

        Text {
            anchors.verticalCenter: parent.verticalCenter
            color: Look.dim
            font.pixelSize: 14
            text: meter.label
        }
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            visible: meter.draws
            width: 48
            height: 4
            radius: 2
            color: Look.edge

            Rectangle {
                anchors.left: parent.left
                // Even a little shows as a dot.
                width: meter.used <= 0 ? 0 : Math.max(4, parent.width * Math.min(meter.used, 100) / 100)
                height: parent.height
                radius: 2
                color: meter.ink
            }
        }
        Text {
            objectName: "meterNumber"
            anchors.verticalCenter: parent.verticalCenter
            visible: meter.counts || meter.used >= 80
            color: meter.ink
            font.pixelSize: 14
            font.weight: meter.used >= 80 ? Font.DemiBold : Font.Normal
            text: meter.used + "%"
        }
    }
    /// A button in the head.
    component Tool: IconButton {
        anchors.verticalCenter: parent.verticalCenter
        implicitWidth: 32
        implicitHeight: 30
    }

    objectName: "panel"
    radius: Look.page
    color: Look.glass(Look.session, Look.sessionSolid, glass.blurred)
    // Among several, the one with the keyboard shows it.
    border.color: state_ === Workspace.State.NeedsYou ? Look.waiting : isFocused && !alone ? Look.focus : Look.edge
    border.width: (state_ === Workspace.State.NeedsYou || isFocused) && !alone ? 2 : 1

    // The rim around the text is no handle for the window.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        onPressed: view.forceActiveFocus()
        // Beside narrow text there is much of it.
        onWheel: wheel => view.turn(wheel.angleDelta.y)
    }
    Item {
        id: header

        objectName: "header"
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.top: parent.top
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: 22
        anchors.rightMargin: 12
        height: 46

        // The upper edge of a window moves it.
        DragHandler {
            enabled: panel.moves
            target: null
            onActiveChanged: if (active)
                panel.Window.window.startSystemMove()
        }
        AssistantIcon {
            id: icon

            objectName: "panelIcon"
            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            width: visible ? 20 : 0
            height: 20
            visible: assistant !== "" || panel.onServer
            assistant: panel.assistant
            onServer: panel.onServer
        }
        // What it is, in which project, and on which branch.
        Text {
            id: name

            objectName: "panelTitle"
            anchors.left: icon.right
            anchors.leftMargin: icon.visible ? 10 : 0
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - status.width - icon.width - anchors.leftMargin - 16)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Look.text
            font.pixelSize: 18
            font.weight: Font.DemiBold
            text: panel.title
        }
        Rectangle {
            id: spot

            objectName: "panelColour"
            anchors.left: name.right
            anchors.leftMargin: 20
            anchors.verticalCenter: parent.verticalCenter
            width: visible ? 9 : 0
            height: 9
            radius: height / 2
            visible: where.visible && panel.projectColour > 0
            color: Look.ofProject(panel.projectColour)
        }
        Text {
            id: where

            /// What the title and the other end leave.
            readonly property real room: header.width - name.width - status.width - 76

            anchors.left: spot.right
            anchors.leftMargin: spot.visible ? 7 : 0
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(0, room))
            elide: Text.ElideRight
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 16
            visible: text !== "" && room > 40
            text: panel.projectName
        }
        Text {
            objectName: "panelBranch"
            anchors.left: where.visible ? where.right : name.right
            anchors.leftMargin: 20
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, Math.max(0, where.room - (where.visible ? where.width + 20 : 0)))
            elide: Text.ElideMiddle
            textFormat: Text.PlainText
            color: Look.dim
            font.pixelSize: 16
            visible: text !== "" && width > 40
            text: panel.branch
        }
        Row {
            id: status

            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            spacing: 10

            Choice {
                objectName: "makeProject"
                anchors.verticalCenter: parent.verticalCenter
                visible: panel.offersProject && panel.width > 560
                implicitHeight: 28
                focusPolicy: Qt.NoFocus
                text: qsTr("Make this folder a project")
                onClicked: panel.workspace.makeProject(panel.itemId)
            }
            // The conversation itself comes first.
            Item {
                id: full

                objectName: "full"
                anchors.verticalCenter: parent.verticalCenter
                visible: panel.talks && panel.full > 0 && panel.width > 420
                width: held.width + 8
                height: 28
                Accessible.role: Accessible.StaticText
                Accessible.name: qsTr("Context") + " " + panel.full + "%"

                Meter {
                    id: held

                    used: panel.full
                    label: qsTr("Context")
                    counts: true
                    draws: panel.width >= 860
                }
                HoverHandler {
                    id: overFull
                }
            }
            Item {
                id: limited

                objectName: "pageLimits"
                anchors.verticalCenter: parent.verticalCenter
                visible: panel.tellsLimits
                width: meters.width + 18
                height: 28
                Accessible.role: Accessible.StaticText
                Accessible.name: panel.limits?.words ?? ""

                Row {
                    id: meters

                    height: parent.height
                    spacing: 18

                    Meter {
                        objectName: "pageSessionLimit"
                        used: panel.limits?.session ?? -1
                        label: qsTr("5 hours")
                    }
                    Meter {
                        objectName: "pageWeekLimit"
                        used: panel.limits?.week ?? -1
                        label: qsTr("Week")
                    }
                }
                Ground {
                    anchors.fill: parent
                    anchors.leftMargin: -8
                    anchors.rightMargin: 10
                    z: -1
                    over: overLimits.hovered
                    ink: Look.button
                }
                Hand {
                    id: overLimits
                }
                TapHandler {
                    onTapped: panel.workspace.refreshLimits()
                }
            }
            Text {
                objectName: "panelAccount"
                anchors.verticalCenter: parent.verticalCenter
                visible: text !== "" && panel.width > 420
                textFormat: Text.PlainText
                color: Look.dim
                text: panel.profile
            }
            Rectangle {
                objectName: "panelProgress"
                anchors.verticalCenter: parent.verticalCenter
                visible: panel.progress >= 0 && panel.width > 420
                width: 72
                height: 4
                radius: 2
                color: Look.edge

                Rectangle {
                    anchors.left: parent.left
                    width: parent.width * Math.max(0, panel.progress) / 100
                    height: parent.height
                    radius: 2
                    color: panel.progressFailed ? Look.failed : Look.ofState(Workspace.State.Working, false)
                }
            }
            Text {
                objectName: "panelWord"
                anchors.verticalCenter: parent.verticalCenter
                color: Look.ofState(panel.state_, false)
                text: panel.word
            }
            StateSign {
                objectName: "panelSign"
                anchors.verticalCenter: parent.verticalCenter
                state_: panel.state_
                colour: Look.ofState(panel.state_, false)
            }
            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: 1
                height: 18
                color: Look.edge
            }
            Row {
                anchors.verticalCenter: parent.verticalCenter
                height: 30
                spacing: 2

                // Where a box is open for writing, it has one of its own.
                SpeakButton {
                    id: speaks

                    objectName: "pageSpeak"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: wanted && !writing.visible && !commands.visible
                    implicitWidth: 30
                    implicitHeight: 30
                    workspace: panel.workspace
                    into: view
                }
                Tool {
                    objectName: "pageMessages"
                    visible: panel.talks && panel.wide
                    ink: messages.visible ? Look.text : Look.dim
                    sign: "M2 3h10M2 7h6M2 11h8"
                    text: qsTr("Your messages in this conversation")
                    onClicked: panel.toggleMessages()
                }
                Tool {
                    objectName: "pageRead"
                    visible: panel.talks && panel.wide
                    sign: "M7 3.5C5.5 2.3 3.5 2 1.5 2.3v9C3.5 11 5.5 11.3 7 12.5c1.5-1.2 3.5-1.5 5.5-1.2v-9C10.5 2 8.5 2.3 7 3.5zM7 3.5v9"
                    text: qsTr("Read the reply as a page")
                    onClicked: {
                        panel.workspace.show(panel.itemId);
                        panel.readingWanted();
                    }
                }
                Ground {
                    id: changed

                    objectName: "pageChanges"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: panel.talks && tally.files > 0 && panel.wide
                    width: counted.width + 18
                    height: 30
                    over: overChanged.hovered
                    ink: Look.button
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("What changed") + ", " + qsTr("Files: %1").arg(tally.files)
                    Accessible.onPressAction: panel.changesRequested()

                    Row {
                        id: counted

                        anchors.horizontalCenter: parent.horizontalCenter
                        height: parent.height
                        spacing: 8

                        Shape {
                            anchors.verticalCenter: parent.verticalCenter
                            width: 14
                            height: 14
                            preferredRendererType: Shape.CurveRenderer

                            ShapePath {
                                strokeColor: Look.mix(Look.dim, Look.text, changed.share)
                                strokeWidth: 1.5
                                fillColor: "transparent"
                                capStyle: ShapePath.RoundCap
                                PathSvg {
                                    path: "M4 1.5v7M.8 5h6.4M8.5 11h5"
                                }
                            }
                        }
                        Text {
                            id: files

                            anchors.verticalCenter: parent.verticalCenter
                            color: Look.dim
                            font.pixelSize: 14
                            text: tally.files
                        }
                        Counts {
                            anchors.baseline: files.baseline
                            added: tally.added
                            removed: tally.removed
                        }
                    }
                    Hand {
                        id: overChanged
                    }
                    TapHandler {
                        onTapped: panel.changesRequested()
                    }
                }
                Ground {
                    id: called

                    readonly property int running: panel.calls.reduce((all, count) => all + count.running, 0)
                    readonly property int all: panel.calls.reduce((all, count) => all + count.all, 0)

                    objectName: "pageCalls"
                    anchors.verticalCenter: parent.verticalCenter
                    visible: all > 0 && panel.wide
                    width: callParts.width + 18
                    height: 30
                    over: overCalls.hovered
                    ink: Look.button
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Calls to other AIs") + ", " + callMarks.inWords
                    Accessible.onPressAction: panel.callsRequested()

                    Row {
                        id: callParts

                        anchors.horizontalCenter: parent.horizontalCenter
                        height: parent.height
                        spacing: 7

                        CallMarks {
                            id: callMarks

                            anchors.verticalCenter: parent.verticalCenter
                            calls: panel.calls
                            numbers: false
                            size: 16
                            spacing: 4
                        }
                        StateSign {
                            objectName: "pageCallsSign"
                            anchors.verticalCenter: parent.verticalCenter
                            width: 13
                            scale: 13 / 17
                            visible: called.running > 0
                            state_: Workspace.State.Working
                            colour: Look.ofState(Workspace.State.Working, false)
                        }
                        Text {
                            objectName: "pageCallsNumber"
                            anchors.verticalCenter: parent.verticalCenter
                            color: Look.mix(Look.dim, Look.text, called.share)
                            font.pixelSize: 14
                            text: called.running > 0 ? called.running : called.all
                        }
                    }
                    Hand {
                        id: overCalls
                    }
                    TapHandler {
                        onTapped: panel.callsRequested()
                    }
                }
                Tool {
                    objectName: "pageFind"
                    visible: panel.wide
                    sign: "M6 1.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M9.4 9.4l3.1 3.1"
                    text: qsTr("Find in this session")
                    onClicked: {
                        panel.workspace.show(panel.itemId);
                        view.perform(Workspace.Act.Find);
                    }
                }
                Tool {
                    id: more

                    objectName: "pageMenu"
                    wide: 2.6
                    sign: "M2.5 7h.01M7 7h.01M11.5 7h.01"
                    text: qsTr("Menu")
                    onClicked: menu.below(more)
                }
            }
            IconButton {
                readonly property bool whole: panel.workspace.whole

                objectName: "wholePanel"
                anchors.verticalCenter: parent.verticalCenter
                visible: !panel.apart && panel.workspace.together.length > 1
                implicitWidth: 28
                implicitHeight: 28
                ink: whole ? Look.focus : Look.dim
                sign: whole ? "M12.5 1.5L8.5 5.5M8.5 2v3.5H12M1.5 12.5l4-4M2 8.5h3.5V12" : "M8.5 5.5l4-4M9 1.5h3.5V5M5.5 8.5l-4 4M1.5 9v3.5H5"
                text: whole ? qsTr("Show the others again") : qsTr("Give this session the whole place")
                onClicked: {
                    panel.workspace.show(panel.itemId);
                    panel.workspace.act(Workspace.Act.Whole);
                }
            }
            IconButton {
                objectName: "backToOthers"
                anchors.verticalCenter: parent.verticalCenter
                visible: panel.apart
                implicitWidth: 28
                implicitHeight: 28
                // An arrow into a frame.
                sign: "M12.5 6V1.5h-11v11H6M12.5 12.5L7 7M7 11V7h4"
                text: qsTr("Back to the other sessions")
                onClicked: panel.workspace.setApart(panel.itemId, false)
            }
            IconButton {
                objectName: "closePanel"
                anchors.verticalCenter: parent.verticalCenter
                visible: !panel.alone
                implicitWidth: 28
                implicitHeight: 28
                sign: "M3 3l8 8M11 3l-8 8"
                text: qsTr("Close the session")
                onClicked: panel.closeRequested()
            }
        }
    }
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: header.bottom
        anchors.margins: panel.border.width
        anchors.bottomMargin: 0
        height: 1
        color: Look.edge
    }
    Item {
        id: holder

        anchors.fill: parent
        anchors.margins: 14
        anchors.topMargin: header.height + 10
        anchors.bottomMargin: 14 + guide.height
        anchors.leftMargin: 22 + spare + (panel.fromRight ? messages.taken : 0)
        anchors.rightMargin: 22 + spare + (panel.fromRight ? 0 : messages.taken)

        /// What lines of a hundred letters leave on each side of a wide page.
        readonly property real spare: {
            if (!panel.workspace.extras.includes("easy_width"))
                return 0;
            return Math.max(0, Math.floor((panel.width - 44 - messages.taken - 100 * view.cellSize.width) / 2));
        }

        Item {
            // The band behind the person's words is wider than the text.
            x: -10
            y: -5
            width: holder.width + 20
            height: holder.height + 5
            clip: writing.visible || commands.visible

            Item {
                x: 10
                y: 5
                width: holder.width
                height: holder.height

                TerminalView {
                    id: view

                    width: parent.width
                    height: parent.height
                    // What was said last stays in sight above the writing box.
                    // Below what happened meanwhile, as far as there is room.
                    y: {
                        const free = Math.round(parent.height - covered - filled);
                        return Math.min(free, meanwhile.visible ? Math.round(meanwhile.y + meanwhile.height + 8 - holder.y) : 0);
                    }
                    /// What stands above the lower edge, over the text.
                    readonly property real covered: writing.visible ? writing.height + 10 : (commands.visible ? commands.height + 10 : 0) + (fix.visible ? fix.height + 10 : 0)
                    workspace: panel.workspace
                    session: panel.itemId
                    // This also makes it known to screen readers. The rest they ask the view.
                    Accessible.role: Accessible.Terminal
                    spokenName: panel.title
                    claude: panel.claude
                    textSize: panel.workspace.textSize
                    arrowsFollowText: panel.workspace.arrowsFollowText
                    keepsOnTop: panel.workspace.extras.includes("command_on_top")
                    takesAnswers: panel.talks && panel.state_ === Workspace.State.NeedsYou && panel.workspace.extras.includes("press_answers")
                    night: Look.night
                    naskh: panel.workspace.naskh
                    onOpenRequested: (address, line) => {
                        if (view.isPage(address, line))
                            panel.pageRequested(address);
                        else
                            view.open(address, line);
                    }
                    onFindRequested: {
                        if (!messages.beside)
                            messages.close();
                        find.open();
                    }
                    onFoldRequested: folded.open()
                    onTold: words => toast.say(words)
                    onMenuRequested: (at, address, selected) => menu.about(at, address, selected)
                    onWriteRequested: {
                        if (panel.talks)
                            writing.open();
                        else
                            panel.workspace.advise(panel.noBox);
                    }
                    onActiveFocusChanged: if (activeFocus) {
                        writing.chosen = false;
                        if (commands.wanted)
                            Qt.callLater(commands.takeFocus);
                    }

                    Repeater {
                        model: view.answers
                        delegate: Ground {
                            id: row

                            required property var modelData

                            objectName: "answer"
                            // Behind the text.
                            z: -1
                            x: modelData.area.x
                            y: modelData.area.y + 1
                            width: modelData.area.width
                            height: modelData.area.height - 2
                            over: press.containsMouse
                            rest: 0.5
                            ink: press.pressed ? Look.buttonHovered : Look.button
                            border.color: modelData.chosen ? Look.dim : "transparent"

                            // It lies above the text, and takes the press from it.
                            MouseArea {
                                id: press

                                parent: view
                                x: row.x
                                y: row.y
                                width: row.width
                                height: row.height
                                hoverEnabled: true
                                cursorShape: Qt.PointingHandCursor
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Answer %1: %2").arg(row.modelData.number).arg(row.modelData.words)
                                Accessible.onPressAction: view.choose(row.modelData.number)
                                // With Ctrl a link is opened, and with Shift text is selected.
                                onPressed: mouse => mouse.accepted = mouse.modifiers === Qt.NoModifier
                                onClicked: view.choose(row.modelData.number)
                            }
                            Rectangle {
                                parent: view
                                x: row.modelData.key.x
                                y: row.modelData.key.y + (view.cellSize.height - height) / 2
                                width: row.modelData.key.width
                                height: Math.round(view.cellSize.height * 0.72)
                                radius: 4
                                color: row.modelData.chosen ? Look.text : Look.session
                                border.color: row.modelData.chosen ? Look.text : Look.rim

                                Text {
                                    anchors.centerIn: parent
                                    color: row.modelData.chosen ? Look.session : Look.text
                                    font.pixelSize: Math.round(parent.height * 0.68)
                                    font.weight: Font.DemiBold
                                    text: row.modelData.number
                                }
                            }
                        }
                    }
                    Repeater {
                        model: view.hints
                        delegate: Rectangle {
                            required property var modelData

                            objectName: "hint"
                            // Over the beginning of what it stands for.
                            x: Math.min(Math.max(0, modelData.x - width / 2), view.width - width)
                            y: modelData.y + (view.cellSize.height - height) / 2
                            width: letters.implicitWidth + 10
                            height: Math.min(24, view.cellSize.height)
                            radius: 4
                            color: Look.focus

                            Text {
                                id: letters

                                anchors.centerIn: parent
                                color: Look.inkOnFocus
                                font.pixelSize: Math.min(15, parent.height - 5)
                                font.weight: Font.Bold
                                text: parent.modelData.letters
                            }
                        }
                    }
                }
            }
        }
    }
    Rectangle {
        id: onTop

        objectName: "onTop"
        visible: view.onTop !== "" && !writing.visible
        z: 3
        x: holder.x - 8
        y: holder.y - 4
        width: holder.width + 16
        height: Math.max(28, view.cellSize.height + 6)
        radius: Look.control
        color: Look.notice
        border.color: Look.mix(Look.rim, Look.focus, nearTop.share)
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Go up to this command: %1").arg(view.onTop)
        Accessible.onPressAction: view.scrollTo(view.onTopRow)

        Text {
            objectName: "onTopLine"
            anchors.fill: parent
            anchors.leftMargin: 8
            anchors.rightMargin: 8
            verticalAlignment: Text.AlignVCenter
            // A command is read from the left, whatever is in it.
            horizontalAlignment: Text.AlignLeft
            LayoutMirroring.enabled: false
            elide: Text.ElideRight
            textFormat: Text.PlainText
            font: view.letters
            color: Look.text
            text: view.onTop
        }
        Fade {
            id: nearTop

            to: overTop.hovered ? 1 : 0
        }
        HoverHandler {
            id: overTop

            cursorShape: Qt.PointingHandCursor
        }
        TapHandler {
            onTapped: view.scrollTo(view.onTopRow)
        }
    }
    FoldedOutput {
        id: folded

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        x: 10
        y: holder.y - 4
        z: 6
        width: parent.width - 20
        height: parent.height - y - 10
        view: view
        onHasKeyboardChanged: if (hasKeyboard)
            panel.workspace.show(panel.itemId)
    }
    FailedMarks {
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        // Across from the bar that shows the place.
        anchors.left: parent.left
        anchors.leftMargin: 3
        anchors.top: holder.top
        anchors.bottom: holder.bottom
        anchors.bottomMargin: panel.raised
        width: 17
        z: 4
        view: view
        firstRow: view.y
    }
    PlaceBar {
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        anchors.right: parent.right
        anchors.rightMargin: 4
        anchors.top: holder.top
        anchors.bottom: holder.bottom
        anchors.bottomMargin: panel.raised
        view: view
    }
    Tip {
        objectName: "speakTip"
        visible: speaks.hovered && speaks.visible && !speaks.listens
        z: 5
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.top: header.bottom
        longest: Math.min(420, panel.width - 24)
        text: {
            const keys = panel.workspace.keysOf(Workspace.Act.Speak);
            const how = qsTr("Type by speaking. Press once to begin and once more to end, or hold it while you speak.");
            return keys === "" ? how : how + " " + panel.workspace.isolated(keys);
        }
    }
    Tip {
        objectName: "fullTip"
        visible: overFull.hovered && full.visible
        z: 5
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.top: header.bottom
        longest: Math.min(420, panel.width - 24)
        text: qsTr("At 100%, %1 shortens the conversation by itself, and details get lost. /compact does it now, at a moment you choose. %2 begins a new one.").arg(panel.claude ? "Claude Code" : panel.speaker).arg(panel.claude ? "/clear" : "/new")
    }
    Tip {
        objectName: "pageLimitsTip"
        visible: overLimits.hovered && limited.visible
        z: 5
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.top: header.bottom
        longest: Math.min(420, panel.width - 24)
        text: panel.limits?.words ?? ""
    }
    Away {
        id: meanwhile

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.margins: 12
        // The search stands there, too.
        y: header.height + (find.visible && !find.hides ? find.height + 12 : 6)
        z: 5
        workspace: panel.workspace
        session: panel.itemId
        wanted: panel.away
        onReadingWanted: {
            panel.workspace.show(panel.itemId);
            panel.readingWanted();
        }
        onChangesWanted: panel.changesRequested()
    }
    Connections {
        target: view

        function onTyped() {
            meanwhile.dismiss();
        }
    }
    PictureTip {
        z: 6
        view: view
        workspace: panel.workspace
        room: Qt.rect(8, header.height + 4, panel.width - 16, panel.height - header.height - 12)
        words: Qt.rect(holder.x + view.pictureWords.x, holder.y + view.y + view.pictureWords.y, view.pictureWords.width, view.pictureWords.height)
    }
    LinkTip {
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.left: parent.left
        anchors.leftMargin: 12
        // Not over the link itself.
        y: view.pointedY + holder.y + view.y > panel.height - 90 - panel.raised ? header.height + 6 : panel.height - height - 12 - panel.raised
        view: view
    }
    PopMenu {
        id: menu

        property string address
        property bool selected

        /// It has what the head has no room for.
        property bool whole

        function about(at: point, link: string, marked: bool) {
            address = link;
            selected = marked;
            whole = false;
            popup(view, at.x, at.y);
        }
        /// Opens it under a button.
        function below(button: Item) {
            address = "";
            selected = false;
            whole = panel.talks && !panel.wide;
            popup(button, panel.fromRight ? 0 : button.width - width, button.height + 4);
        }

        objectName: "textMenu"
        onClosed: panel.takeFocus()

        PopItem {
            text: qsTr("Your messages in this conversation")
            visible: menu.whole
            onTriggered: Qt.callLater(panel.toggleMessages)
        }
        PopItem {
            text: qsTr("Read the reply as a page")
            visible: menu.whole
            onTriggered: Qt.callLater(panel.readingWanted)
        }
        PopItem {
            text: qsTr("What changed")
            visible: menu.whole
            onTriggered: Qt.callLater(panel.changesRequested)
        }
        PopItem {
            text: qsTr("Calls to other AIs")
            visible: menu.whole && panel.calls.length > 0
            onTriggered: Qt.callLater(panel.callsRequested)
        }
        PopItem {
            text: qsTr("Open the link")
            visible: menu.address !== ""
            onTriggered: view.followLink()
        }
        PopItem {
            text: qsTr("Copy the address")
            visible: menu.address !== ""
            onTriggered: view.copyAddress()
        }
        PopItem {
            text: qsTr("Copy")
            visible: menu.selected
            onTriggered: {
                view.perform(Workspace.Act.Copy);
                panel.workspace.wentLong(Workspace.Way.Copy);
            }
        }
        PopItem {
            text: qsTr("Paste")
            onTriggered: {
                view.perform(Workspace.Act.Paste);
                panel.workspace.wentLong(Workspace.Way.Paste);
            }
        }
        PopItem {
            text: panel.talks ? qsTr("Copy %1's last reply").arg(panel.speaker) : qsTr("Copy the last output")
            onTriggered: view.perform(Workspace.Act.CopyOutput)
        }
        PopItem {
            text: qsTr("Ask the helper")
            visible: panel.workspace.extras.includes("ai")
            onTriggered: Qt.callLater(() => panel.helpRequested(view, panel.claude))
        }
        PopItem {
            text: qsTr("Save all of the text…")
            onTriggered: panel.saveRequested(view)
        }
        PopItem {
            text: qsTr("Open all of the text in the editor")
            onTriggered: view.editText()
        }
        PopItem {
            text: qsTr("Find")
            onTriggered: Qt.callLater(() => view.perform(Workspace.Act.Find))
        }
    }
    MessagesPanel {
        id: messages

        readonly property bool beside: panel.width >= 880
        /// What it takes from the text.
        readonly property real taken: visible && beside ? width + 6 : 0

        LayoutMirroring.enabled: panel.fromRight
        LayoutMirroring.childrenInherit: true
        z: 5
        anchors.right: parent.right
        // The bar that shows the place stands behind it.
        anchors.rightMargin: 20
        anchors.top: header.bottom
        anchors.topMargin: 8
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 14 + panel.raised
        width: Math.min(380, panel.width - 40)
        workspace: panel.workspace
        session: panel.itemId
        state_: panel.state_
        onPlaceWanted: place => {
            panel.workspace.show(panel.itemId);
            panel.placeWanted(place);
        }
        onClosed: panel.takeFocus()
        onHasKeyboardChanged: if (hasKeyboard)
            panel.workspace.show(panel.itemId)
    }
    WritingBox {
        id: writing

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 14
        anchors.bottomMargin: 14 + guide.height
        workspace: panel.workspace
        view: view
        session: panel.itemId
        speaker: panel.talks ? panel.speaker : ""
        most: panel.height / 2
    }
    Guide {
        id: guide

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: panel.border.width
        view: view
        wanted: panel.workspace.extras.includes("guide")
        onClaudeWanted: panel.claudeWanted()
        onPracticeWanted: panel.workspace.practise()
    }
    CommandBox {
        id: commands

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 14
        anchors.bottomMargin: 14 + guide.height
        workspace: panel.workspace
        view: view
        session: panel.itemId
        most: panel.height / 2
    }
    FindBar {
        id: find

        workspace: panel.workspace
        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        anchors.right: parent.right
        anchors.rightMargin: 14 + messages.taken
        // In the upper corner, unless what it found is there.
        y: hides ? parent.height - height - 14 - panel.raised : header.height + 6
        view: view
        corner: Qt.point(holder.x, holder.y + view.y)
        talks: panel.talks
        onHasKeyboardChanged: if (hasKeyboard)
            panel.workspace.show(panel.itemId)
        onEverywhereRequested: words => panel.everywhereRequested(words)
        onElsewhereRequested: (session, words, pattern) => panel.elsewhereRequested(session, words, pattern)
    }
    Fix {
        id: fix

        view: view
        // Right below the prompt, where a command begins.
        x: holder.x + 6
        y: Math.min(holder.y + view.y + view.filled + 4, parent.height - height - 6 - panel.raised)
        width: Math.min(implicitWidth, parent.width - 2 * x)
    }
    Column {
        id: asked

        readonly property real lowest: parent.height - height - 24 - panel.lifted
        readonly property real shownFrom: holder.y + view.y
        /// The command a question is about stays in sight.
        readonly property bool covers: notice.stops && !commands.visible && view.typedFrom >= 0 && lowest < shownFrom + view.filled + 8

        LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
        LayoutMirroring.childrenInherit: true
        y: {
            if (!covers)
                return lowest;
            const below = shownFrom + view.filled + 8;
            if (below + height + 8 <= parent.height - panel.lifted)
                return below;
            const above = shownFrom + view.typedFrom - height - 8;
            return above >= header.height + 8 ? above : lowest;
        }
        anchors.horizontalCenter: parent.horizontalCenter
        width: parent.width
        spacing: 12

        Text {
            objectName: "ending"
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.min(implicitWidth, parent.width - 48)
            visible: view.ending !== ""
            wrapMode: Text.Wrap
            horizontalAlignment: Text.AlignHCenter
            color: Look.failed
            textFormat: Text.PlainText
            text: view.ending + "\n" + qsTr("Enter starts it again.")
        }
        Toast {
            id: toast

            anchors.horizontalCenter: parent.horizontalCenter
        }
        Offer {
            view: view
            anchors.horizontalCenter: parent.horizontalCenter
        }
        Notice {
            id: notice

            view: view
            anchors.horizontalCenter: parent.horizontalCenter
        }
    }
}
