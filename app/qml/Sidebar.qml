pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import Seaglass

/// Projects, the sessions in them, and how each one stands.
Rectangle {
    id: side

    required property Workspace workspace
    required property Stage stage
    required property Updates updates
    /// It lies over a session, for a moment.
    required property bool over
    /// The keys that go to a session are held down, all but its number.
    required property bool numbers

    signal closeRequested(int session)
    signal settingsWanted
    signal folderWanted
    signal conversationsWanted
    /// Whom a session called, or a conversation that is not open.
    signal callsWanted(int session)
    signal earlierCallsWanted(talk talk)
    signal restartAsked
    signal newsAsked
    signal versionAsked
    /// The person is done here.
    signal finished
    signal chosen

    /// Lets Up, Down, Enter and Escape work here.
    function takeFocus() {
        list.currentIndex = rowOf(workspace.focused);
        if (list.currentIndex < 0)
            step(1);
        list.forceActiveFocus();
    }
    function rename(session: int) {
        if (rowOf(session) < 0)
            workspace.setFolded(workspace.projectNumberOf(session), false);
        const row = list.itemAtIndex(rowOf(session)) as Row_;
        if (row)
            row.rename();
    }
    function rowOf(session: int): int {
        for (let index = 0; index < list.count; ++index) {
            const row = list.itemAtIndex(index) as Row_;
            if (row && row.isSession && row.itemId === session)
                return index;
        }
        return -1;
    }
    function step(by: int) {
        for (let index = list.currentIndex + by; index >= 0 && index < list.count; index += by) {
            const row = list.itemAtIndex(index) as Row_;
            // A folded project stands for those in it.
            if (row && (row.isSession || row.folded)) {
                list.currentIndex = index;
                return;
            }
        }
    }

    /// While its edge is dragged.
    property int dragged: 0
    readonly property int usual: 272

    objectName: "sidebar"
    width: Math.max(220, Math.min(dragged || workspace.sidebarWidth || usual, 560, (parent?.width ?? 1200) / 2))
    radius: Look.page
    // Beside the sessions it has no ground of its own, only the glass.
    color: over ? Look.side : "transparent"
    border.color: over ? Look.edge : "transparent"

    // No session behind it hears the mouse.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
        enabled: side.over
        acceptedButtons: Qt.AllButtons
    }

    component Row_: Item {
        id: row

        required property int index
        required property int kind
        required property int itemId
        required property int project
        required property string title
        required property string name
        required property int state_
        required property string word
        required property string folder
        required property bool offersProject
        required property bool keeps
        required property int projectColour
        required property string branch
        required property bool onServer
        required property string words
        required property string address
        required property string line
        required property int progress
        required property bool progressFailed
        required property string last
        required property string since
        required property int number
        required property string assistant
        required property string assistantName
        required property string profile
        required property string account
        required property bool unread
        required property bool done
        required property bool folded
        required property int count
        required property var calls
        /// There is more to say about it than its name and how it stands.
        readonly property bool hasFacts: side.workspace.rowLines > 1 && (profile + last + branch + words + address !== "" || calls.length > 0)
        /// How many lines that takes: what was said has two if the person wants three.
        readonly property int factLines: !hasFacts ? 0 : saying.visible ? saying.lineCount : 1
        readonly property int lines: 1 + factLines + (line !== "" ? 1 : 0)
        readonly property bool needsYou: state_ === Workspace.State.NeedsYou
        /// It works, wants something or has something new. The mark of what rests is grey.
        /// An AI is done here. That stays until it has something new to do.
        readonly property bool isDone: done && (state_ === Workspace.State.Idle || state_ === Workspace.State.Finished)
        readonly property bool lives: needsYou || unread || state_ === Workspace.State.Working
        /// Its buttons are there, in the place of how it stands.
        readonly property bool showsButtons: isSession && hover.hovered && !renaming && !showsNumber && !drag.active
        readonly property bool showsNumber: side.numbers && number > 0
        readonly property bool isSession: kind === RowsModel.Kind.Session
        readonly property bool isProject: kind === RowsModel.Kind.Project
        readonly property bool isShown: isSession && side.workspace.shown.includes(itemId)
        readonly property bool isCurrent: isSession && side.workspace.focused === itemId
        property bool renaming: false

        function rename() {
            renaming = true;
            field.text = name || title;
            field.selectAll();
            field.forceActiveFocus();
        }
        function choose() {
            if (!isSession) {
                fold(false);
                return;
            }
            side.workspace.show(itemId);
            side.workspace.wentLong(Workspace.Way.Sessions);
            side.chosen();
            side.stage.takeFocus();
        }

        /// Lists the sessions of this project, or not.
        function fold(away: bool) {
            side.workspace.setFolded(project, away);
        }

        objectName: isSession ? "sessionRow" : "projectRow"
        width: ListView.view?.width ?? 0
        height: isSession ? 16 + lines * 20 : index === 0 ? 30 : 42
        opacity: drag.active ? 0.5 : 1
        Accessible.role: Accessible.ListItem
        Accessible.name: [row.title, assistantName === row.title ? "" : assistantName, profile, isDone ? qsTr("reply finished") : row.word, row.since, words, onServer ? qsTr("on a server") : "", branch, row.folded ? qsTr("folded, sessions: %1").arg(row.count) : "", ...row.calls.map(count => count.words)].filter(part => part !== "").join(", ")

        onIsCurrentChanged: if (isCurrent)
            place.go(row)
        Component.onCompleted: if (isCurrent)
            place.go(row)

        // The one with the keyboard has its ground from `place`.
        Ground {
            anchors.fill: parent
            visible: row.isSession && !row.isCurrent
            over: hover.hovered
            ink: Look.mark(1)
            rest: row.isShown ? 0.5 : 0
            light: row.isShown ? 0.6 : 0.32
        }
        Fade {
            id: near

            to: hover.hovered ? 1 : 0
        }
        Rectangle {
            anchors.fill: parent
            visible: row.ListView.isCurrentItem && list.activeFocus
            radius: Look.control
            color: "transparent"
            border.color: Look.sideFocus
            border.width: 2
        }
        // What works in it. Marks and colours stand in one column, and names in another.
        AssistantIcon {
            id: icon

            objectName: "rowIcon"
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.verticalCenter: title.verticalCenter
            width: 20
            height: 20
            visible: row.isSession
            assistant: row.assistant
            onServer: row.onServer
            rests: !row.lives
            colour: Look.sideDim
        }
        Rectangle {
            id: spot

            objectName: "rowColour"
            anchors.left: parent.left
            anchors.leftMargin: 16
            anchors.verticalCenter: title.verticalCenter
            width: 8
            height: 8
            radius: height / 2
            visible: row.isProject && row.projectColour > 0
            color: Look.ofProject(row.projectColour)
        }
        Text {
            id: title

            objectName: "rowTitle"
            anchors.left: parent.left
            anchors.leftMargin: 40
            width: {
                const room = row.width - 40 - 8 - 10;
                if (row.isSession)
                    return room - (called.visible && !called.below ? called.width + called.anchors.rightMargin - 10 : row.showsButtons ? buttons.width : stands.width);
                const most = room - inside.width - more.width;
                return Math.min(implicitWidth, most - (shared.visible ? Math.min(shared.implicitWidth + 10, most * 0.4) : 0));
            }
            // Arabic letters are taller, but the lines stand the same.
            height: 22
            verticalAlignment: Text.AlignVCenter
            y: row.isSession ? 7 : row.height - height - 4
            visible: !row.renaming
            elide: Text.ElideRight
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignLeft
            font.pixelSize: row.isSession ? 16 : 14
            // What is new or waits stands out, as an unread letter does.
            font.weight: row.isSession && (row.unread || row.needsYou) ? Font.Bold : Font.Medium
            color: row.isSession && (row.lives || row.isCurrent) ? Look.text : Look.mix(row.isSession ? Look.sideQuiet : Look.sideDim, Look.text, near.share)
            text: row.title
        }
        // How it stands and since when. What needs the person says so in words, a
        // quiet one only how old it is, and the others have a sign.
        Row {
            id: stands

            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: title.verticalCenter
            visible: row.isSession && !row.renaming && !row.showsButtons
            spacing: 7

            Text {
                objectName: "rowSince"
                anchors.verticalCenter: parent.verticalCenter
                visible: text !== "" && !row.showsNumber && !row.needsYou && row.progress < 0
                font.pixelSize: 14
                color: Look.sideDim
                text: row.since
            }
            // The key that goes there.
            Text {
                objectName: "rowNumber"
                visible: row.showsNumber
                color: Look.text
                font.pixelSize: 14
                font.weight: Font.DemiBold
                text: row.number
            }
            Text {
                objectName: "rowWord"
                anchors.verticalCenter: parent.verticalCenter
                visible: !row.showsNumber && (row.needsYou || row.progress >= 0)
                color: Look.ofState(row.state_, true)
                font.pixelSize: 14
                font.weight: Font.DemiBold
                text: row.word
            }
            StateSign {
                objectName: "rowSign"
                anchors.verticalCenter: parent.verticalCenter
                visible: path !== "" && !row.showsNumber && row.progress < 0
                state_: row.isDone ? Workspace.State.Finished : row.state_
                // One that was seen, and is not in sight now, keeps it in grey.
                colour: row.isDone && !row.unread && !row.isShown ? Look.sideDim : Look.ofState(state_, true)
            }
        }
        Row {
            id: buttons

            anchors.right: parent.right
            anchors.rightMargin: 6
            anchors.verticalCenter: title.verticalCenter
            visible: row.showsButtons
            opacity: near.share
            spacing: 2

            IconButton {
                objectName: "rowMenu"
                width: 24
                height: 24
                ink: Look.sideDim
                sign: "M2.5 7h.01M7 7h.01M11.5 7h.01"
                wide: 2.4
                text: qsTr("Menu of %1").arg(row.title)
                onClicked: sessionMenu.about(row)
            }
            IconButton {
                objectName: "rowClose"
                width: 24
                height: 24
                ink: Look.sideDim
                sign: "M3 3l8 8M11 3l-8 8"
                text: qsTr("Close %1").arg(row.title)
                onClicked: side.closeRequested(row.itemId)
            }
        }
        // Whom it called, at the end of the second line. With one line, it stands
        // before the time and stays there while the mouse brings the buttons.
        CalledButton {
            id: called

            readonly property bool below: side.workspace.rowLines > 1

            anchors.right: parent.right
            anchors.rightMargin: below ? 6 : Math.max(stands.width + 10, buttons.width + 6) + 3
            anchors.top: below ? title.bottom : title.top
            anchors.topMargin: below ? 0 : 1
            calls: row.isSession && !row.renaming ? row.calls : []
            onClicked: side.callsWanted(row.itemId)
        }
        // The branch of a project, which is that of its sessions.
        Text {
            id: shared

            objectName: "projectBranch"
            anchors.left: title.right
            anchors.leftMargin: 10
            anchors.right: inside.left
            anchors.rightMargin: 8
            anchors.verticalCenter: title.verticalCenter
            visible: row.isProject && !row.folded && row.branch !== ""
            elide: Text.ElideMiddle
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignRight
            font.pixelSize: 14
            color: Look.sideDim
            text: row.branch
        }
        // The profile of an AI, or what ran last, and then what was said there.
        Text {
            id: facts

            objectName: "rowFacts"
            anchors.left: title.left
            anchors.top: title.bottom
            height: 20
            verticalAlignment: Text.AlignVCenter
            width: Math.min(implicitWidth, (row.width - 50 - (called.below ? called.width : 0)) * (row.words + row.address + ownBranch.text === "" ? 1 : 0.5))
            visible: row.isSession && row.hasFacts && text !== ""
            elide: Text.ElideRight
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignLeft
            font.family: row.profile === "" ? side.workspace.latinFont : Application.font.family
            font.pixelSize: 14
            font.weight: row.words === "" ? Font.Normal : Font.Medium
            color: Look.sideDim
            text: row.profile || row.last
        }
        Text {
            id: saying

            objectName: "rowWords"
            anchors.left: facts.visible ? facts.right : title.left
            anchors.leftMargin: facts.visible ? 10 : 0
            anchors.right: ownBranch.visible ? ownBranch.left : called.visible && called.below ? called.left : parent.right
            anchors.rightMargin: 10
            anchors.top: title.bottom
            verticalAlignment: Text.AlignVCenter
            visible: row.isSession && row.hasFacts && text !== ""
            elide: Text.ElideRight
            wrapMode: Text.Wrap
            maximumLineCount: side.workspace.rowLines - 1
            lineHeightMode: Text.FixedHeight
            lineHeight: 20
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignLeft
            font.pixelSize: 14
            color: row.needsYou ? Look.text : Look.sideDim
            text: row.words
        }
        T.Button {
            id: server

            /// Where it begins, from the side on which a line begins.
            readonly property real begins: {
                const after = facts.visible ? facts : title;
                const near = LayoutMirroring.enabled ? row.width - after.x - after.width : after.x;
                return facts.visible ? near + facts.width + 10 : near;
            }

            objectName: "rowAddress"
            anchors.left: facts.visible ? facts.right : title.left
            anchors.leftMargin: facts.visible ? 10 : 0
            anchors.top: title.bottom
            height: 20
            width: Math.min(implicitContentWidth, row.width - 10 - (called.below ? called.width : 0) - begins)
            visible: row.isSession && row.hasFacts && row.address !== ""
            focusPolicy: Qt.NoFocus
            text: row.address.replace(/^https?:\/\//, "").replace(/\/$/, "")
            Accessible.name: qsTr("Open %1").arg(text)
            onClicked: Qt.openUrlExternally(row.address)
            contentItem: Text {
                verticalAlignment: Text.AlignVCenter
                horizontalAlignment: Text.AlignLeft
                elide: Text.ElideRight
                textFormat: Text.PlainText
                font.family: side.workspace.latinFont
                font.pixelSize: 14
                font.underline: server.hovered
                color: Look.sideFocus
                text: server.text
            }

            Hand {}
        }
        // Only another one than that of the project.
        Text {
            id: ownBranch

            objectName: "rowBranch"
            anchors.right: called.visible && called.below ? called.left : parent.right
            anchors.rightMargin: 10
            anchors.top: title.bottom
            width: Math.min(implicitWidth, (row.width - 50 - (called.below ? called.width : 0)) * 0.4)
            height: 20
            verticalAlignment: Text.AlignVCenter
            visible: row.isSession && row.hasFacts && text !== "" && row.address === ""
            elide: Text.ElideMiddle
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignRight
            font.pixelSize: 14
            color: Look.sideDim
            text: row.isSession ? row.branch : ""
        }
        Text {
            objectName: "rowLine"
            anchors.left: title.left
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.top: title.bottom
            anchors.topMargin: 20 * row.factLines
            height: 20
            verticalAlignment: Text.AlignVCenter
            visible: row.isSession && text !== ""
            elide: Text.ElideRight
            textFormat: Text.PlainText
            horizontalAlignment: Text.AlignLeft
            font.family: side.workspace.latinFont
            font.pixelSize: 14
            color: Look.sideDim
            text: row.line
        }
        Rectangle {
            objectName: "rowProgress"
            anchors.left: parent.left
            anchors.leftMargin: 10
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 2
            width: (parent.width - 20) * row.progress / 100
            height: 2
            radius: 1
            visible: row.progress >= 0
            color: row.progressFailed ? Look.sideFailed : Look.ofState(Workspace.State.Working, true)
        }
        TextInput {
            id: field

            objectName: "nameField"
            anchors.left: parent.left
            anchors.leftMargin: 40
            anchors.right: parent.right
            anchors.rightMargin: 10
            anchors.verticalCenter: title.verticalCenter
            visible: row.renaming
            clip: true
            selectByMouse: true
            maximumLength: 100
            color: Look.text
            selectionColor: Look.sideFocus
            selectedTextColor: Look.inkOnFocus
            font.pixelSize: 16
            onAccepted: {
                side.workspace.rename(row.itemId, text.trim());
                row.renaming = false;
                side.finished();
            }
            Keys.onEscapePressed: {
                row.renaming = false;
                side.finished();
            }
            onActiveFocusChanged: if (!activeFocus)
                row.renaming = false
        }
        // What a folded project holds, and how it stands there.
        Row {
            id: inside

            anchors.right: more.left
            anchors.rightMargin: 4
            anchors.verticalCenter: title.verticalCenter
            visible: !row.isSession
            spacing: 8

            Text {
                objectName: "foldedWord"
                anchors.verticalCenter: parent.verticalCenter
                visible: row.folded && row.state_ === Workspace.State.NeedsYou
                color: Look.ofState(row.state_, true)
                font.pixelSize: 14
                font.weight: Font.DemiBold
                text: row.word
            }
            StateSign {
                objectName: "foldedSign"
                anchors.verticalCenter: parent.verticalCenter
                visible: row.folded && path !== ""
                state_: row.state_
                colour: Look.ofState(row.state_, true)
            }
            Text {
                objectName: "foldedCount"
                anchors.verticalCenter: parent.verticalCenter
                visible: row.folded
                color: Look.sideDim
                font.pixelSize: 14
                text: row.count
            }
            FoldSign {
                objectName: "foldSign"
                anchors.verticalCenter: parent.verticalCenter
                visible: row.folded || (hover.hovered && row.count > 0)
                open: !row.folded
                fromRight: Application.layoutDirection === Qt.RightToLeft
            }
        }
        IconButton {
            id: more

            objectName: "openHere"
            anchors.right: parent.right
            anchors.rightMargin: 4
            anchors.verticalCenter: title.verticalCenter
            width: visible ? 26 : 0
            height: 26
            visible: !row.isSession
            opacity: 0.55 + 0.45 * near.share
            turns: 90
            ink: Look.sideDim
            sign: "M7 2v10M2 7h10"
            text: qsTr("New session in %1").arg(row.title)
            onClicked: side.workspace.openIn(row.itemId)
        }
        HoverHandler {
            id: hover

            cursorShape: row.isSession || row.count > 0 ? Qt.PointingHandCursor : Qt.ArrowCursor
        }
        TapHandler {
            enabled: row.isSession
            onTapped: row.choose()
            onDoubleTapped: row.rename()
        }
        TapHandler {
            enabled: !row.isSession && row.count > 0
            onTapped: row.fold(!row.folded)
        }
        // Resting on it, or coming to it with the keys, shows what it is about.
        readonly property bool rests: isSession && !renaming && !drag.active && (hover.hovered || (ListView.isCurrentItem && list.activeFocus))

        onRestsChanged: {
            if (rests)
                peek.wait(row);
            else
                peek.leave(row);
        }
        Component.onDestruction: peek.leave(row)
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: {
                if (row.isSession)
                    sessionMenu.about(row);
                else if (row.isProject)
                    projectMenu.about(row);
            }
        }
        DragHandler {
            id: drag

            target: null
            enabled: row.kind !== RowsModel.Kind.Other && !row.renaming
            onCentroidChanged: if (active)
                side.dragOver(row, centroid.scenePosition)
            onActiveChanged: if (!active)
                side.drop(row)
            // Taken away, it moves nothing.
            onCanceled: side.forgetDrag()
        }
    }

    /// One line that can be pressed, with something in the column of the marks.
    component Past: T.Button {
        id: past

        property string since
        /// With which AI, where that is not only Claude.
        property string speaker
        property color ink: Look.sideDim
        /// Whom a conversation called.
        property var calls: []
        default property alias mark: marks.data

        signal callsPressed

        width: list.width
        height: 30
        focusPolicy: Qt.NoFocus
        Accessible.name: [text, speaker, since, ...calls.map(count => count.words)].filter(part => part !== "").join(", ")
        background: Ground {
            id: under

            over: past.hovered
            down: past.pressed
            ink: Look.mark(1)
            light: 0.32
            deep: 0.6
        }

        Hand {}
        contentItem: Item {
            Item {
                id: marks

                anchors.left: parent.left
                anchors.leftMargin: 10
                width: 20
                height: parent.height
            }
            Text {
                anchors.left: marks.right
                anchors.leftMargin: 10
                anchors.right: called.visible ? called.left : age.left
                anchors.rightMargin: 8
                anchors.verticalCenter: parent.verticalCenter
                elide: Text.ElideRight
                textFormat: Text.PlainText
                horizontalAlignment: Text.AlignLeft
                font.pixelSize: past.font.pixelSize
                font.weight: past.font.weight
                color: Look.mix(Look.sideDim, Look.text, Math.min(1, under.share / under.light))
                text: past.text
            }
            CalledButton {
                id: called

                anchors.right: age.left
                anchors.rightMargin: 4
                anchors.verticalCenter: parent.verticalCenter
                calls: past.calls
                onClicked: past.callsPressed()
            }
            Text {
                id: age

                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                font.pixelSize: 14
                color: Look.sideDim
                text: past.since
            }
        }
    }
    /// The last conversations that are not open. A press goes on with one.
    component Earlier_: Column {
        id: earlier

        readonly property bool folded: side.workspace.earlierFolded
        /// Where there are only those with Claude, nobody has to say so.
        readonly property bool mixed: side.workspace.earlier.some(one => one.talk.assistant !== "claude")

        objectName: "earlier"
        width: ListView.view?.width ?? 0
        visible: side.workspace.earlier.length > 0
        height: visible ? implicitHeight : 0

        Item {
            width: parent.width
            height: 21

            Rectangle {
                y: 12
                width: parent.width
                height: 1
                color: Look.edge
            }
        }
        Past {
            objectName: "earlierHead"
            text: qsTr("Earlier")
            font.pixelSize: 14
            font.weight: Font.Medium
            Accessible.name: earlier.folded ? qsTr("Earlier conversations, folded") : qsTr("Earlier conversations")
            onClicked: side.workspace.earlierFolded = !earlier.folded

            FoldSign {
                anchors.centerIn: parent
                open: !earlier.folded
                fromRight: Application.layoutDirection === Qt.RightToLeft
            }
        }
        Repeater {
            model: earlier.folded ? [] : side.workspace.earlier

            Past {
                id: talk

                required property var modelData

                objectName: "earlierTalk"
                text: modelData.title
                since: modelData.since
                speaker: earlier.mixed ? modelData.talk.speaker : ""
                calls: modelData.calls
                font.pixelSize: 15
                onCallsPressed: side.earlierCallsWanted(modelData.talk)
                onClicked: {
                    side.workspace.resume(modelData.talk);
                    side.chosen();
                    side.stage.takeFocus();
                }

                AssistantIcon {
                    objectName: "earlierMark"
                    anchors.centerIn: parent
                    width: 14
                    height: 14
                    visible: earlier.mixed
                    assistant: talk.modelData.talk.assistant
                    rests: true
                }
                Rectangle {
                    // Beside the mark there is room for it in the margin.
                    x: (parent.width - width) / 2 - (earlier.mixed ? 14 : 0) * (Application.layoutDirection === Qt.RightToLeft ? -1 : 1)
                    anchors.verticalCenter: parent.verticalCenter
                    width: 6
                    height: 6
                    radius: 3
                    visible: talk.modelData.colour > 0
                    color: Look.ofProject(talk.modelData.colour)
                }
            }
        }
        Past {
            objectName: "allConversations"
            visible: !earlier.folded
            text: qsTr("All conversations")
            font.pixelSize: 15
            onClicked: side.conversationsWanted()
        }
    }

    /// Where a dragged row would go: before which row, or `count`; -1 is nowhere.
    property int gapAt: -1

    function forgetDrag() {
        gapAt = -1;
        stage.target = 0;
    }
    function dragOver(row: Row_, at: point) {
        forgetDrag();
        const onStage = stage.mapFromItem(null, at.x, at.y);
        if (stage.contains(onStage) && !side.contains(side.mapFromItem(null, at.x, at.y))) {
            if (row.isSession && !row.isShown && workspace.shown.length < 4)
                stage.target = stage.sessionAt(onStage.x, onStage.y);
            return;
        }
        const y = list.mapFromItem(null, at.x, at.y).y + list.contentY;
        const over = list.indexAt(list.width / 2, y);
        const other = list.itemAtIndex(over < 0 ? list.count - 1 : over) as Row_;
        if (!other)
            return;
        const after = y > other.y + other.height / 2;
        if (row.isSession) {
            // It belongs to its folder, so it stays with its project.
            if (other.isSession && other.project === row.project)
                gapAt = other.index + (after ? 1 : 0);
            else if (!other.isSession && other.project === row.project)
                gapAt = other.index + 1;
            return;
        }
        // A project goes before another one, or after all of them.
        let index = after ? other.index + 1 : other.index;
        while (index < list.count && (list.itemAtIndex(index) as Row_).isSession)
            ++index;
        gapAt = index;
    }
    function drop(row: Row_) {
        const beside = stage.target;
        const gap = gapAt;
        forgetDrag();
        if (beside > 0) {
            workspace.showBeside(row.itemId, beside);
            chosen();
        } else if (gap >= 0) {
            const next = gap < list.count ? list.itemAtIndex(gap) as Row_ : null;
            if (row.isSession)
                workspace.moveSession(row.itemId, next && next.isSession ? next.itemId : 0);
            else
                workspace.moveProject(row.itemId, next && next.isProject ? next.itemId : 0);
        }
    }

    ListView {
        id: list

        objectName: "rows"
        anchors.fill: parent
        anchors.margins: side.over ? 8 : 0
        anchors.bottomMargin: 44 + (limits.visible ? limits.height + 16 : 0) + (news.visible ? news.height + 16 : 0)
        clip: true
        model: side.workspace.rows
        spacing: 2
        delegate: Row_ {}
        // Every row exists, so moving with the keys finds them all.
        cacheBuffer: 100000
        keyNavigationEnabled: false
        // Only the keys need a current row. The list would go on drawing it
        // after it is gone, if nothing else is left.
        currentIndex: -1
        onActiveFocusChanged: if (!activeFocus)
            currentIndex = -1
        onContentYChanged: peek.forget()
        // The wheel moves the list; a press is for its rows.
        acceptedButtons: Qt.NoButton
        boundsBehavior: Flickable.StopAtBounds
        footer: Earlier_ {}
        Keys.onUpPressed: side.step(-1)
        Keys.onDownPressed: side.step(1)
        Keys.onReturnPressed: (currentItem as Row_)?.choose()
        Keys.onEnterPressed: (currentItem as Row_)?.choose()
        Keys.onEscapePressed: side.finished()
        Keys.onPressed: event => {
            const row = currentItem as Row_;
            // Towards the edge a project is folded, and away from it it opens.
            const inwards = Application.layoutDirection === Qt.RightToLeft ? Qt.Key_Left : Qt.Key_Right;
            const outwards = inwards === Qt.Key_Left ? Qt.Key_Right : Qt.Key_Left;
            if (!row)
                return;
            if (event.key === Qt.Key_F2 && row.isSession) {
                row.rename();
            } else if (event.key === outwards && !row.folded) {
                const project = row.project;
                row.fold(true);
                for (let index = 0; index < count; ++index) {
                    const other = itemAtIndex(index) as Row_;
                    if (other && !other.isSession && other.project === project)
                        currentIndex = index;
                }
            } else if (event.key === inwards && row.folded) {
                row.fold(false);
            } else {
                return;
            }
            event.accepted = true;
        }

        // The ground of the session with the keyboard: that of the page beside it. It
        // glides when the person goes to another one.
        Rectangle {
            id: place

            property Row_ on: null
            /// How far it still is from there.
            property real away: 0

            function go(to: Row_) {
                const from = on;
                on = to;
                glide.stop();
                away = 0;
                if (!from || from === to || !Look.moves)
                    return;
                away = from.y - to.y;
                glide.start();
            }

            objectName: "place"
            parent: list.contentItem
            z: -1
            visible: on?.isCurrent ?? false
            y: (on?.y ?? 0) + away
            width: list.width
            height: on?.height ?? 0
            radius: Look.control
            color: Look.mark(0.8)
            border.color: Look.edge

            NumberAnimation {
                id: glide

                target: place
                property: "away"
                to: 0
                duration: 170
                easing.type: Easing.OutCubic
            }
        }
        Rectangle {
            parent: list.contentItem
            visible: side.gapAt >= 0
            x: 6
            y: {
                const next = side.gapAt < list.count ? list.itemAtIndex(side.gapAt) : null;
                const last = list.itemAtIndex(list.count - 1);
                return (next ? next.y : last ? last.y + last.height : 0) - 1;
            }
            z: 1
            width: list.width - 12
            height: 2
            radius: 1
            color: Look.sideFocus
        }
    }
    NewsCard {
        id: news

        updates: side.updates
        goesOn: side.workspace.keepRunning
        // The sessions need the room more.
        visible: kind !== NewsCard.Kind.None && side.height >= 420
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: limits.visible ? limits.top : foot.top
        anchors.margins: side.over ? 8 : 0
        anchors.bottomMargin: 12
        onRestartAsked: side.restartAsked()
        onNewsAsked: side.newsAsked()
        onVersionAsked: side.versionAsked()
    }
    Limits {
        id: limits

        workspace: side.workspace
        visible: hasAny
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: foot.top
        anchors.margins: 10
    }
    Item {
        id: foot

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: side.over ? 8 : 0
        height: 34

        // A sign says that it can be pressed, and the word what it does.
        component Word: T.Button {
            id: word

            required property string sign
            /// How far it turns under the mouse. It looks the same there.
            property real turns: 0
            readonly property real near: Math.min(1, beneath.share / beneath.light)

            implicitWidth: label.implicitWidth + 16 + 8 + 20
            implicitHeight: 34
            focusPolicy: Qt.NoFocus
            Accessible.name: text
            background: Ground {
                id: beneath

                over: word.hovered
                down: word.pressed
                ink: Look.mark(1)
                light: 0.4
                deep: 0.7
            }

            Hand {}
            contentItem: Item {
                Shape {
                    id: drawn

                    anchors.left: parent.left
                    anchors.leftMargin: 10
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16
                    height: 16
                    rotation: word.turns * word.near
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {
                        strokeColor: Look.mix(Look.sideDim, Look.text, word.near)
                        strokeWidth: 1.5
                        fillColor: "transparent"
                        capStyle: ShapePath.RoundCap
                        joinStyle: ShapePath.RoundJoin
                        PathSvg {
                            path: word.sign
                        }
                    }
                }
                Text {
                    id: label

                    anchors.left: drawn.right
                    anchors.leftMargin: 8
                    anchors.verticalCenter: parent.verticalCenter
                    color: Look.mix(Look.sideDim, Look.text, word.near)
                    font.pixelSize: 16
                    text: word.text
                }
            }
        }
        Word {
            objectName: "addProject"
            sign: "M8 2.5v11M2.5 8h11"
            turns: 90
            anchors.left: parent.left
            text: qsTr("Add a project")
            onClicked: side.folderWanted()
        }
        Word {
            objectName: "openSettings"
            sign: "M6.76 2.85L6.95 0.98L9.05 0.98L9.24 2.85L10.77 3.48L12.22 2.29L13.71 3.78L12.52 5.23L13.15 6.76L15.02 6.95L15.02 9.05L13.15 9.24L12.52 10.77L13.71 12.22L12.22 13.71L10.77 12.52L9.24 13.15L9.05 15.02L6.95 15.02L6.76 13.15L5.23 12.52L3.78 13.71L2.29 12.22L3.48 10.77L2.85 9.24L0.98 9.05L0.98 6.95L2.85 6.76L3.48 5.23L2.29 3.78L3.78 2.29L5.23 3.48ZM10.3 8a2.3 2.3 0 1 1-4.6 0a2.3 2.3 0 1 1 4.6 0Z"
            anchors.right: parent.right
            turns: 45
            text: qsTr("Settings")
            onClicked: side.settingsWanted()
        }
    }
    // Its inner edge gives it more room, or less.
    MouseArea {
        id: edge

        readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
        property real from: 0

        objectName: "sidebarEdge"
        // It is on the other side of the window in Arabic, and mirrored there.
        LayoutMirroring.enabled: fromRight
        anchors.left: parent.right
        anchors.leftMargin: -3
        width: Look.gap + 3
        height: parent.height
        hoverEnabled: true
        preventStealing: true
        cursorShape: Qt.SplitHCursor
        Accessible.role: Accessible.Splitter
        Accessible.name: qsTr("Width of the sidebar")
        onPressed: mouse => from = (fromRight ? -1 : 1) * mapToItem(null, mouse.x, 0).x - side.width
        onPositionChanged: mouse => {
            if (pressed)
                side.dragged = Math.max(1, Math.round((fromRight ? -1 : 1) * mapToItem(null, mouse.x, 0).x - from));
        }
        onReleased: {
            if (side.dragged > 0)
                side.workspace.sidebarWidth = side.width;
            side.dragged = 0;
        }
        onCanceled: side.dragged = 0
        onDoubleClicked: side.workspace.sidebarWidth = 0

        Rectangle {
            anchors.centerIn: parent
            width: 4
            height: Math.min(parent.height, 72)
            radius: 2
            color: Look.sideFocus
            visible: opacity > 0
            opacity: nearEdge.share

            Fade {
                id: nearEdge

                to: edge.containsMouse || edge.pressed ? 1 : 0
            }
        }
    }
    Peek {
        id: peek

        /// The row it is about, or will be.
        property Row_ row: null

        function wait(which: Row_) {
            row = which;
            // Going down the list, the next one comes at once.
            soon.interval = visible ? 80 : 450;
            soon.restart();
        }
        function leave(which: Row_) {
            if (row !== which)
                return;
            row = null;
            soon.interval = 120;
            soon.restart();
        }

        workspace: side.workspace
        z: 10
        x: Application.layoutDirection === Qt.RightToLeft ? -width - Look.gap - 4 : side.width + Look.gap + 4
        width: Math.min(380, (side.parent?.width ?? 800) - side.width - 40)
        title: row?.title ?? ""
        word: row?.word ?? ""
        state_: row?.state_ ?? 0
        since: row?.since ?? ""
        calls: row?.calls ?? []

        Timer {
            id: soon

            onTriggered: {
                if (!peek.row || sessionMenu.visible) {
                    peek.forget();
                    return;
                }
                const at = side.mapFromItem(peek.row, 0, 0).y;
                peek.y = Qt.binding(() => Math.max(0, Math.min(at, side.height - peek.height)));
                peek.about(peek.row.itemId, peek.row.isShown);
            }
        }
    }
    PopMenu {
        id: sessionMenu

        property Row_ row

        function about(which: Row_) {
            row = which;
            peek.forget();
            popup();
        }

        objectName: "sessionMenu"
        PopItem {
            text: qsTr("Rename")
            onTriggered: sessionMenu.row.rename()
        }
        PopItem {
            text: qsTr("Show beside the others")
            visible: !(sessionMenu.row?.isShown ?? true) && side.workspace.shown.length < 4
            onTriggered: side.workspace.showBeside(sessionMenu.row.itemId, side.workspace.focused)
        }
        PopItem {
            text: qsTr("Show alone")
            visible: (sessionMenu.row?.isShown ?? false) && side.workspace.shown.length > 1
            onTriggered: side.workspace.showAlone(sessionMenu.row.itemId)
        }
        PopItem {
            text: qsTr("Open in its own window")
            visible: side.workspace.extras.includes("more_windows") && !side.workspace.apart.includes(sessionMenu.row?.itemId ?? 0)
            onTriggered: side.workspace.setApart(sessionMenu.row.itemId, true)
        }
        PopItem {
            text: qsTr("Make this folder a project")
            visible: sessionMenu.row?.offersProject ?? false
            onTriggered: side.workspace.makeProject(sessionMenu.row.itemId)
        }
        PopItem {
            objectName: "closeRow"
            text: qsTr("Close")
            onTriggered: side.closeRequested(sessionMenu.row.itemId)
        }
    }
    PopMenu {
        id: colourMenu

        property Row_ row

        function about(which: Row_) {
            row = which;
            popup();
        }

        objectName: "colourMenu"
        Instantiator {
            model: [qsTr("No colour"), qsTr("Red"), qsTr("Yellow"), qsTr("Green"), qsTr("Blue"), qsTr("Purple"), qsTr("Pink")]
            onObjectAdded: (at, item) => colourMenu.insertItem(at, item as PopItem)
            onObjectRemoved: (_, item) => colourMenu.removeItem(item as PopItem)

            PopItem {
                id: choice

                required property int index
                required property string modelData

                objectName: "colourItem"
                leftPadding: mirrored ? 12 : 40
                rightPadding: mirrored ? 40 : 12
                text: modelData
                checkable: true
                checked: colourMenu.row?.projectColour === index
                onTriggered: side.workspace.setColour(colourMenu.row.itemId, index)

                Rectangle {
                    x: choice.mirrored ? choice.width - width - 14 : 14
                    anchors.verticalCenter: parent.verticalCenter
                    width: 14
                    height: 14
                    radius: 7
                    color: choice.index > 0 ? Look.ofProject(choice.index) : "transparent"
                    border.color: choice.index > 0 ? Look.notice : Look.dim
                }
            }
        }
    }
    PopMenu {
        id: projectMenu

        property Row_ row
        /// The accounts to choose from, where there is a choice.
        property list<string> accounts

        function about(which: Row_) {
            row = which;
            const found = side.workspace.accounts();
            if (which.account !== "" && !found.includes(which.account))
                found.push(which.account);
            accounts = found.length > 1 || which.account !== "" ? ["", ...found] : [];
            popup();
        }

        objectName: "projectMenu"
        PopItem {
            text: qsTr("New session")
            onTriggered: side.workspace.openIn(projectMenu.row.itemId)
        }
        PopItem {
            objectName: "foldProject"
            text: projectMenu.row?.folded ? qsTr("List its sessions") : qsTr("Fold")
            visible: (projectMenu.row?.count ?? 0) > 0
            onTriggered: projectMenu.row.fold(!projectMenu.row.folded)
        }
        PopItem {
            text: qsTr("Keep output for 14 days")
            checkable: true
            checked: projectMenu.row?.keeps ?? false
            onTriggered: side.workspace.setKeeps(projectMenu.row.itemId, checked)
        }
        PopItem {
            objectName: "projectColour"
            text: qsTr("Colour…")
            onTriggered: colourMenu.about(projectMenu.row)
        }
        PopItem {
            text: qsTr("Remove from the list")
            onTriggered: side.workspace.removeProject(projectMenu.row.itemId)
        }
        PopItem {
            objectName: "accountNote"
            text: qsTr("Its Claude account")
            enabled: false
            visible: projectMenu.accounts.length > 0
        }
        Instantiator {
            model: projectMenu.accounts
            onObjectAdded: (_, item) => projectMenu.addItem(item as PopItem)
            onObjectRemoved: (_, item) => projectMenu.removeItem(item as PopItem)

            PopItem {
                required property string modelData

                objectName: "accountItem"
                text: modelData === "" ? qsTr("As in the shell") : side.workspace.accountName(modelData)
                checkable: true
                checked: projectMenu.row?.account === modelData
                onTriggered: side.workspace.setAccount(projectMenu.row.itemId, modelData)
            }
        }
    }
}
