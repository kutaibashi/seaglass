import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import Seaglass

Window {
    id: window

    /// There is no room beside the session.
    readonly property bool narrow: width < 1100
    /// The sidebar lies over the session for a moment.
    property bool peeking: false
    /// What stands beside the session, or would. There is never more than one.
    readonly property var side: calls.visible ? calls : changes.visible ? changes : reading
    /// Everything that would stop may.
    property bool sure: false
    /// Closed while something works. The sessions are followed without a
    /// window, so that the person hears how it ends.
    property bool away: false
    /// The window that one key brings down from the upper edge.
    property OwnWindow drop: null

    function closeSession(session: int) {
        if (session <= 0)
            return;
        const names = workspace.stops(session);
        const draft = workspace.hasDraft(session);
        palette.close();
        const title = workspace.titleOf(session);
        const close = () => {
            workspace.close(session);
            // It can come back, and nobody would guess the keys.
            closed.say(qsTr("Closed: %1").arg(workspace.isolated(title)), 7000, qsTr("Undo"));
        };
        if (names.length > 0)
            question.ask(() => (draft ? qsTr("A message there was not sent. It would be deleted.") + "\n" : "") + qsTr("Closing the session stops what runs in it:"), names, () => qsTr("Stop and close"), close);
        else if (draft)
            question.ask(() => qsTr("A message there was not sent. It would be deleted."), [], () => qsTr("Delete and close"), close);
        else
            close();
    }
    /// Makes room beside the session for one panel, or for none.
    function clearFor(panel: Item) {
        for (const other of [reading, changes, calls]) {
            if (other !== panel)
                other.close();
        }
    }
    /// Lists the AIs that were called in a session.
    function showCalls(session: int) {
        settings.close();
        peeking = false;
        clearFor(calls);
        if (!stage.own[session])
            workspace.show(session);
        calls.showFor(session);
    }
    /// The same for a conversation that is not open. It stays closed.
    function showEarlierCalls(account: string, conversation: string) {
        settings.close();
        peeking = false;
        clearFor(calls);
        calls.showTalk(account, conversation);
    }
    /// Does what neither the workspace nor a session does alone.
    function perform(act: int) {
        switch (act) {
        case Workspace.Act.Close:
            closeSession(workspace.focused);
            break;
        case Workspace.Act.Sidebar:
            toggleSidebar();
            break;
        case Workspace.Act.Switch:
            settings.close();
            palette.open(Library.Kind.Sessions);
            break;
        case Workspace.Act.Palette:
            settings.close();
            palette.open();
            break;
        case Workspace.Act.Read:
            clearFor(reading);
            reading.toggle();
            break;
        case Workspace.Act.Messages:
            if (side.visible && !side.beside)
                side.close();
            stage.current?.toggleMessages();
            break;
        case Workspace.Act.Changes:
            clearFor(changes);
            changes.toggle();
            break;
        case Workspace.Act.Calls:
            clearFor(calls);
            calls.toggle();
            break;
        case Workspace.Act.Settings:
            settings.open();
            break;
        case Workspace.Act.GoLeft:
            stage.go(-1, 0);
            break;
        case Workspace.Act.GoRight:
            stage.go(1, 0);
            break;
        case Workspace.Act.GoUp:
            stage.go(0, -1);
            break;
        case Workspace.Act.GoDown:
            stage.go(0, 1);
            break;
        case Workspace.Act.CopyOutput:
            if (stage.current)
                stage.current.view.perform(act);
            break;
        case Workspace.Act.CommandBefore:
        case Workspace.Act.CommandAfter:
        case Workspace.Act.Find:
        case Workspace.Act.Fold:
        case Workspace.Act.Hints:
        case Workspace.Act.Write:
            // They are in the session, which must be seen.
            if (side.visible && !side.beside)
                side.close();
            if (stage.current)
                stage.current.view.perform(act);
            break;
        case Workspace.Act.Speak:
            // From the search, which gives the keyboard back first.
            Qt.callLater(() => speaking.begin(false, null));
            break;
        case Workspace.Act.Rename:
        case Workspace.Act.Projects:
            if (!sidebar.visible)
                peeking = true;
            if (act === Workspace.Act.Rename)
                sidebar.rename(workspace.focused);
            else
                sidebar.takeFocus();
            break;
        case Workspace.Act.AddProject:
            folders.open();
            break;
        case Workspace.Act.ReadFile:
            files.open();
            break;
        case Workspace.Act.MakeProject:
            workspace.makeProject(workspace.focused);
            break;
        case Workspace.Act.SaveText:
            if (stage.current)
                saver.save(stage.current.view);
            break;
        case Workspace.Act.EditText:
            if (stage.current)
                stage.current.view.editText();
            break;
        case Workspace.Act.KeepCommand:
            command.keep(workspace.lastCommand(workspace.focused));
            break;
        case Workspace.Act.Ask:
            if (workspace.offers(Workspace.Act.Ask))
                helper.begin(stage.current?.view ?? null, stage.current?.claude ?? false);
            break;
        case Workspace.Act.OwnWindow:
            workspace.setApart(workspace.focused, true);
            break;
        case Workspace.Act.StopAll:
            stopAll();
            break;
        }
    }
    /// Comes before the person, who is in another window of ours.
    function come() {
        uncover();
        glass.raise("");
    }
    /// Shows a Markdown file beside the session.
    function showFile(file: url) {
        clearFor(reading);
        reading.showFile(file);
    }
    /// What is new in the newest version, or in this one.
    function showNews() {
        const newer = updates.offers && !updates.fresh;
        settings.close();
        peeking = false;
        showFile(newer ? updates.news() : updates.changes());
        if (updates.fresh)
            updates.seen();
    }
    /// Puts what installs the newest version at the prompt, or opens its page.
    function getVersion() {
        const line = updates.command();
        if (line === "") {
            Qt.openUrlExternally(updates.page);
            return;
        }
        settings.close();
        peeking = false;
        workspace.putCommand(line);
        giveFocus();
        closed.say(qsTr("Enter installs it. Until then, nothing happens."), 7000);
    }
    /// The window begins again, with the program that is installed now.
    function beginAgain() {
        const names = workspace.stops(0);
        const go = () => {
            updates.beginAgain();
            window.sure = true;
            window.close();
        };
        if (names.length > 0)
            question.ask(() => qsTr("Closing the window stops what runs in it:"), names, () => qsTr("Stop and restart"), go);
        else
            go();
    }
    /// Shows the sessions, whatever lies over them.
    function uncover() {
        palette.close();
        settings.close();
        if (!away)
            return;
        away = false;
        // In the size it had, or maximised.
        visible = true;
        giveFocus();
    }
    /// Brings the person to a session, wherever it is.
    function lead(session: int, token: string) {
        const own = stage.own[session];
        if (own)
            return own.come(token);
        workspace.show(session);
        peeking = false;
        uncover();
        glass.raise(token);
    }
    /// The session at the upper edge comes, or goes again.
    function dropDown(token: string) {
        if (drop?.visible) {
            drop.visible = false;
            return;
        }
        // The first time, this makes the window.
        workspace.dropDown();
        drop?.come(token);
    }
    /// Makes that window for its session, or takes it away.
    function followDrop(session: int) {
        if (drop && drop.session !== session) {
            const old = drop;
            drop = null;
            stage.disown(old.session);
            old.visible = false;
            workspace.setHidden(0);
            old.destroy();
        }
        if (drop || session <= 0)
            return;
        const wishes = {workspace: workspace, session: session, drops: true};
        // Without the part of the desktop that puts it at the edge, it is a
        // window like others.
        const edge = Qt.createComponent("DropWindow.qml");
        drop = (edge.status === Component.Ready ? edge : ordinary).createObject(null, wishes);
        listen(drop);
        stage.adopt(session, drop);
    }
    /// What a window of a session can't do alone.
    function listen(own: OwnWindow) {
        own.closeRequested.connect(() => {
            closeSession(own.session);
            if (question.visible)
                come();
        });
        own.elsewhereRequested.connect(act => {
            if (act === Workspace.Act.Read || act === Workspace.Act.Changes || act === Workspace.Act.Calls) {
                own.panel.view.told(qsTr("This works in the main window."));
                return;
            }
            come();
            if (!workspace.act(act))
                perform(act);
        });
    }
    /// Those that have windows of their own come back.
    function gather() {
        // The list changes meanwhile.
        for (const session of Array.from(workspace.apart))
            workspace.setApart(session, false);
    }
    /// Ends all sessions, and then the program.
    function stopAll() {
        const stop = () => {
            keep();
            workspace.quit(true);
            window.close();
        };
        const names = workspace.stopsEverything();
        if (names.length > 0)
            question.ask(() => qsTr("This stops what runs in all sessions:"), names, () => qsTr("Stop and close"), stop);
        else
            stop();
    }
    /// Gives the keyboard back to where it was.
    function giveFocus() {
        if (settings.opened) {
            settings.takeFocus();
            return;
        }
        if (palette.visible) {
            palette.takeFocus();
            return;
        }
        stage.takeFocus();
        if (side.visible && (side.chosen || !side.beside) && !stage.asked)
            side.takeFocus();
    }
    function toggleSidebar() {
        if (narrow)
            peeking = !peeking;
        else
            workspace.sidebarHidden = !workspace.sidebarHidden;
        if (!sidebar.visible)
            giveFocus();
    }

    width: 1200
    height: 780
    minimumWidth: 360
    minimumHeight: 200
    flags: Qt.Window | Qt.FramelessWindowHint
    color: "transparent"
    title: stage.title || qsTr("Terminal")
    onActiveFocusItemChanged: if (activeFocusItem instanceof TerminalView)
        side.chosen = false

    Component.onCompleted: {
        const size = workspace.windowSize();
        if (size.width >= minimumWidth && size.height >= minimumHeight) {
            width = size.width;
            height = size.height;
        }
        if (workspace.windowMaximised())
            showMaximized();
        else
            show();
        stage.takeFocus();
    }
    onClosing: close => {
        const names = sure ? [] : workspace.stops(0);
        palette.close();
        if (names.length > 0) {
            close.accepted = false;
            question.ask(() => qsTr("Closing the window stops what runs in it:"), names, () => qsTr("Stop and close"), () => {
                window.sure = true;
                window.close();
            });
            return;
        }
        keep();
        gather();
        if (!sure && workspace.works()) {
            close.accepted = false;
            away = true;
            hide();
            return;
        }
        workspace.quit();
    }

    function keep() {
        if (visibility === Window.Windowed)
            workspace.keepWindow(width, height, false);
        else if (visibility === Window.Maximized)
            workspace.keepWindow(workspace.windowSize().width, workspace.windowSize().height, true);
    }
    onWidthChanged: keepSoon.restart()
    onHeightChanged: keepSoon.restart()
    onVisibilityChanged: keepSoon.restart()

    Timer {
        interval: 1000
        repeat: true
        running: window.away
        onTriggered: {
            if (workspace.works() || alerts.anyShown() || window.drop?.visible)
                return;
            stop();
            workspace.quit();
            Qt.quit();
        }
    }
    Timer {
        id: keepSoon

        interval: 500
        onTriggered: window.keep()
    }
    Binding {
        target: Look
        property: "night"
        value: workspace.theme === Workspace.Theme.Night
        when: workspace.theme !== Workspace.Theme.Desktop
        restoreMode: Binding.RestoreBinding
    }
    Binding {
        target: Look
        property: "solid"
        value: workspace.solidPanels
    }
    Binding {
        target: Look
        property: "session"
        value: Look.night ? workspace.nightGround : workspace.dayGround
    }
    Binding {
        target: Look
        property: "corner"
        value: window.visibility === Window.Windowed ? Look.body : 0
    }
    Binding {
        target: Look
        property: "tint"
        value: workspace.tint
    }
    // The desktop may be set otherwise meanwhile.
    onActiveChanged: Look.moves = workspace.animates()
    Workspace {
        id: workspace
    }
    Alerts {
        id: alerts

        workspace: workspace
        onClicked: (session, token) => {
            window.lead(session, token);
        }
    }
    Tray {
        shown: workspace.extras.includes("tray")
        waits: workspace.waitingWords
        onClicked: token => {
            const waits = workspace.waitingSession;
            window.lead(waits > 0 ? waits : workspace.focused, token);
        }
    }
    ListModel {
        id: apart

        // Only what is new or gone changes, so that the other windows stay.
        function follow() {
            const dropped = workspace.apart.includes(workspace.dropped) ? workspace.dropped : 0;
            window.followDrop(dropped);
            const now = workspace.apart.filter(session => session !== dropped);
            for (let at = count - 1; at >= 0; --at) {
                if (!now.includes(get(at).session))
                    remove(at);
            }
            for (const session of now) {
                let known = false;
                for (let at = 0; at < count; ++at)
                    known = known || get(at).session === session;
                if (!known)
                    append({session: session});
            }
        }
    }
    Instantiator {
        model: apart
        delegate: OwnWindow {
            workspace: keys.workspace
            Component.onCompleted: window.listen(this)
        }
        onObjectAdded: (_, object) => stage.adopt(object.session, object)
        onObjectRemoved: (_, object) => {
            stage.disown(object.session);
            // It goes a little later, and the program doesn't end while there is
            // a window in sight.
            object.visible = false;
        }
    }
    Component {
        id: ordinary

        OwnWindow {}
    }
    GlobalKey {
        wanted: workspace.extras.includes("drop_down")
        what: qsTr("Bring a session down from the top, or hide it")
        suggested: "LOGO+F12"
        onPressed: token => window.dropDown(token)
        onRefused: workspace.advise(qsTr("The desktop gave no key for the session at the top."))
    }
    Connections {
        target: workspace

        function onPageWanted(session, file, name) {
            // It must not cover the session, nor take away what the person reads,
            // and it stands only beside its own session.
            const free = !side.visible || (side === reading && !side.chosen && reading.host === session);
            if (reading.beside && workspace.shown.includes(session) && free)
                reading.offerFile(session, file);
            else
                workspace.advise(qsTr("A program wants to show you this page: %1").arg(workspace.isolated(name)));
        }
        function onApartChanged() {
            apart.follow();
        }
        function onApartWanted(session) {
            stage.own[session]?.come("");
        }
        function onSettingsChanged() {
            for (const session of Array.from(workspace.apart)) {
                const setting = session === workspace.dropped ? "drop_down" : "more_windows";
                if (!workspace.extras.includes(setting))
                    workspace.setApart(session, false);
            }
        }
    }
    Awake {
        workspace: workspace
    }
    WindowKeys {
        id: keys

        anchors.fill: parent
        focus: true
        workspace: workspace
        onAsked: act => window.perform(act)
        onActing: act => {
            switch (act) {
            case Workspace.Act.Palette:
            case Workspace.Act.Switch:
                settings.close();
                break;
            case Workspace.Act.Settings:
                palette.close();
                break;
            case Workspace.Act.Bigger:
            case Workspace.Act.Smaller:
            case Workspace.Act.NormalSize:
                palette.close();
                break;
            case Workspace.Act.Copy:
                // Sessions do it themselves, so this is a field.
                if (side.hasKeyboard)
                    side.copy();
                else if (window.activeFocusItem instanceof TextInput)
                    (window.activeFocusItem as TextInput).copy();
                else if (window.activeFocusItem instanceof TextEdit)
                    (window.activeFocusItem as TextEdit).copy();
                break;
            case Workspace.Act.Paste:
                if (window.activeFocusItem?.pastePictures?.())
                    break;
                if (window.activeFocusItem instanceof TextInput)
                    (window.activeFocusItem as TextInput).paste();
                else if (window.activeFocusItem instanceof TextEdit)
                    (window.activeFocusItem as TextEdit).paste();
                break;
            default:
                palette.close();
                settings.close();
            }
        }

        Glass {
            id: glass

            night: Look.night
            anchors.fill: parent
            panels: [body]
        }
        // One piece of glass. The pages lie on it.
        Rectangle {
            id: body

            objectName: "body"
            anchors.fill: parent
            radius: Look.corner
            color: Look.glass(Look.side, Look.sideSolid, glass.blurred)
            border.color: Look.edge
        }
        TopBar {
            id: top

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            workspace: workspace
            searching: palette.visible
            onWanted: window.perform(Workspace.Act.Palette)
            onSidebarWanted: {
                palette.close();
                settings.close();
                window.toggleSidebar();
            }
            onLed: session => window.lead(session, "")
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
        }
        Item {
            id: below

            readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
            readonly property bool beside: !window.narrow && !workspace.sidebarHidden
            /// What the sidebar leaves.
            readonly property real start: beside && !fromRight ? sidebar.width + Look.gap : 0
            readonly property real room: beside ? width - sidebar.width - Look.gap : width

            anchors.fill: parent
            anchors.margins: Look.gap
            anchors.topMargin: top.height

            Stage {
                id: stage

                x: below.start + (side.visible && side.beside && below.fromRight ? side.width + Look.gap : 0)
                width: below.room - (side.visible && side.beside ? side.width + Look.gap : 0)
                height: below.height
                workspace: workspace
                glass: glass
                searching: palette.visible
                onTyped: words => palette.look(words)
                onProjectWanted: folders.open()
                onReadingAsked: (session, account, conversation, folder) => {
                    window.clearFor(reading);
                    reading.showTalk(session, account, conversation, folder);
                }
                asked: question.visible || claudeStart.visible || command.visible || helper.visible || palette.visible || settings.opened || (side.visible && !side.beside)
                onCloseRequested: session => window.closeSession(session)
                onSaveRequested: view => saver.save(view)
                onClaudeWanted: claudeStart.open()
                onHelpRequested: (view, claude) => {
                    if (own[view.session])
                        window.come();
                    helper.begin(view, claude);
                }
                onEverywhereRequested: words => palette.look(words)
                onPageRequested: file => window.showFile(file)
                onPlaceWanted: (session, place) => {
                    if (own[session])
                        window.come();
                    window.clearFor(reading);
                    reading.showAt(session, place);
                }
                onReadingWanted: session => {
                    if (own[session])
                        window.come();
                    if (!reading.visible)
                        window.perform(Workspace.Act.Read);
                }
                onCallsRequested: session => {
                    if (own[session])
                        window.come();
                    else
                        workspace.show(session);
                    window.clearFor(calls);
                    calls.toggleFor(session);
                }
                onChangesRequested: session => {
                    if (own[session])
                        window.come();
                    workspace.show(session);
                    window.perform(Workspace.Act.Changes);
                }
            }
            ReadingPanel {
                id: reading

                beside: below.room >= 860
                width: beside ? Math.min(760, Math.round(below.room * 0.45)) : below.room
                height: below.height
                x: below.start + (beside && !below.fromRight ? below.room - width : 0)
                workspace: workspace
                // Over a session, it must hide the text there.
                blurred: glass.blurred && beside
                onFinished: window.giveFocus()
            }
            ChangesPanel {
                id: changes

                beside: reading.beside
                width: reading.width
                height: below.height
                x: reading.x
                workspace: workspace
                blurred: reading.blurred
                onFinished: window.giveFocus()
                onMessageWanted: (session, words) => {
                    if (!stage.write(session, words))
                        return;
                    forgetNotes();
                    // It is read there before it is sent.
                    if (!beside)
                        close();
                }
            }
            CallsPanel {
                id: calls

                beside: reading.beside
                width: reading.width
                height: below.height
                x: reading.x
                workspace: workspace
                blurred: reading.blurred
                onFinished: window.giveFocus()
                onPageWanted: file => window.showFile(file)
            }
            Sidebar {
                id: sidebar

                LayoutMirroring.enabled: below.fromRight
                LayoutMirroring.childrenInherit: true
                visible: below.beside || window.peeking
                x: below.fromRight ? below.width - width : 0
                height: below.height
                workspace: workspace
                stage: stage
                over: !below.beside
                numbers: keys.showsNumbers
                onCloseRequested: session => window.closeSession(session)
                onFolderWanted: folders.open()
                onCallsWanted: session => window.showCalls(session)
                onEarlierCallsWanted: (account, conversation) => window.showEarlierCalls(account, conversation)
                onConversationsWanted: {
                    window.peeking = false;
                    settings.close();
                    palette.open(Library.Kind.Talks);
                }
                onSettingsWanted: {
                    window.peeking = false;
                    settings.open();
                }
                updates: updates
                onRestartAsked: window.beginAgain()
                onNewsAsked: window.showNews()
                onVersionAsked: window.getVersion()
                onChosen: window.peeking = false
                onFinished: {
                    window.peeking = false;
                    window.giveFocus();
                }
            }
            Toast {
                id: closed

                objectName: "closedToast"
                LayoutMirroring.enabled: below.fromRight
                LayoutMirroring.childrenInherit: true
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 24 + (stage.current?.lifted ?? 0)
                x: stage.x + (stage.width - width) / 2
                onActed: workspace.act(Workspace.Act.Reopen)
            }
            Rectangle {
                objectName: "advice"
                LayoutMirroring.enabled: below.fromRight
                LayoutMirroring.childrenInherit: true
                // The settings panel says them itself.
                visible: workspace.notices.length > 0 && !settings.opened
                anchors.bottom: parent.bottom
                // Above the box the person types in.
                anchors.bottomMargin: 24 + (stage.current?.lifted ?? 0)
                x: stage.x + (stage.width - width) / 2
                width: Math.min(stage.width - 48, 640)
                height: advice.implicitHeight + 32
                radius: Look.page
                color: Look.notice
                border.color: Look.edge

                RowLayout {
                    id: advice

                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 12

                    Text {
                        objectName: "adviceText"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        color: Look.text
                        text: workspace.notices.join("\n")
                    }
                    Choice {
                        objectName: "adviceSeen"
                        Layout.alignment: Qt.AlignBottom
                        focusPolicy: Qt.NoFocus
                        text: qsTr("OK")
                        onClicked: workspace.dismissNotices()
                    }
                }
            }
        }
        Palette {
            id: palette

            LayoutMirroring.enabled: below.fromRight
            LayoutMirroring.childrenInherit: true
            // It covers the bar it comes from.
            anchors.fill: parent
            barX: top.barX
            barWidth: top.barWidth
            settings: settings
            workspace: workspace
            onStartAsked: words => workspace.startClaude(words)
            onClosed: {
                window.peeking = false;
                keys.holdEnter();
                window.giveFocus();
            }
            onBlanksAsked: line => command.fill(line)
            onKeepingAsked: line => command.keep(line)
            onMessageAsked: words => stage.write(workspace.focused, words)
            onReadingAsked: (session, account, conversation, folder) => {
                window.clearFor(reading);
                reading.showTalk(session, account, conversation, folder);
            }
            onAsked: act => {
                // Some acts are those of the session, the others of the window.
                if (!(stage.current && stage.current.view.perform(act)) && !workspace.act(act))
                    window.perform(act);
            }
        }
        SettingsPanel {
            id: settings

            above: top.height
            LayoutMirroring.enabled: below.fromRight
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            anchors.topMargin: top.height
            workspace: workspace
            onClosed: {
                keys.holdEnter();
                window.giveFocus();
            }
            onAsked: (what, yes, then) => {
                // It may come from the search, which would lie over the question.
                palette.close();
                question.ask(what, [], yes, then);
            }
            onClaudeWanted: claudeStart.open()
            updates: updates
            onRestartAsked: window.beginAgain()
            onVersionAsked: window.getVersion()
            onPageAsked: file => {
                close();
                window.showFile(file);
            }
        }
        SavedCommand {
            id: command

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            workspace: workspace
            onClosed: {
                keys.holdEnter();
                window.giveFocus();
            }
        }
        HelperBox {
            id: helper

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            workspace: workspace
            onClosed: {
                keys.holdEnter();
                window.giveFocus();
            }
        }
        Question {
            id: question

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            onClosed: window.giveFocus()
        }
        FirstQuestion {
            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            anchors.topMargin: top.height
            workspace: workspace
            onAnswered: answer => {
                window.giveFocus();
                if (answer === "claude")
                    claudeStart.open();
            }
        }
        ClaudeStart {
            id: claudeStart

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            anchors.fill: parent
            anchors.topMargin: top.height
            workspace: workspace
            onFolderWanted: folders.open()
            onClosed: {
                keys.holdEnter();
                window.giveFocus();
            }
        }
        SpeakBox {
            id: speaking

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            workspace: workspace
            keys: keys
            session: stage.current?.view ?? null
        }
    }
    Updates {
        id: updates

        wanted: workspace.checkUpdates
    }
    FolderChooser {
        id: folders

        title: qsTr("Choose the folder of the project")
        onChosen: folder => workspace.addProject(folder)
        // Without the desktop's own window, Qt's does.
        onUnavailable: {
            plain.active = true;
            (plain.item as FolderDialog).open();
        }
    }
    FolderChooser {
        id: files

        title: qsTr("Choose a Markdown file")
        filter: "Markdown"
        folder: workspace.folderOf(workspace.focused)
        onChosen: file => window.showFile(file)
        onUnavailable: {
            plainFiles.active = true;
            (plainFiles.item as FileDialog).open();
        }
    }
    FolderChooser {
        id: saver

        property TerminalView view

        function save(from: TerminalView) {
            view = from;
            folder = workspace.folderOf(from.session);
            suggested = qsTr("Session") + " " + Qt.formatDateTime(new Date(), "yyyy-MM-dd hh.mm") + ".txt";
            open();
        }

        objectName: "saver"
        title: qsTr("Save the text of this session")
        onChosen: file => view?.saveText(file)
        onUnavailable: {
            plainSaver.active = true;
            (plainSaver.item as FileDialog).open();
        }
    }
    Loader {
        id: plainSaver

        active: false
        sourceComponent: FileDialog {
            title: saver.title
            fileMode: FileDialog.SaveFile
            onAccepted: saver.view?.saveText(selectedFile)
        }
    }
    Loader {
        id: plainFiles

        active: false
        sourceComponent: FileDialog {
            title: files.title
            nameFilters: ["Markdown (*.md *.markdown)"]
            onAccepted: window.showFile(selectedFile)
        }
    }
    Loader {
        id: plain

        active: false
        sourceComponent: FolderDialog {
            title: folders.title
            onAccepted: workspace.addProject(selectedFolder)
        }
    }
}
