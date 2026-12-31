pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// The sessions side by side: one, two columns, one beside two, or two by two.
Item {
    id: stage

    required property Workspace workspace
    required property Glass glass
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// A session is dragged here and would land beside this one.
    property int target: 0
    property SessionPanel current: null
    /// The windows of sessions that have their own, by session.
    property var own: ({})
    /// The search is open.
    property bool searching: false
    /// A question is open and has the keyboard.
    property bool asked: false
    /// What the session with the keyboard is about.
    /// The accounts whose limits stand on a page here.
    readonly property var limitsTold: {
        const told = [];
        for (let index = 0; index < panels.count; ++index) {
            const panel = panels.itemAt(index) as SessionPanel;
            if (panel && panel.tellsLimits && !panel.apart && workspace.shown.indexOf(panel.itemId) >= 0)
                told.push(panel.account);
        }
        return told;
    }
    readonly property string title: current ? current.view.title || current.title : ""

    /// Where the lines are while they are dragged, or -1.
    property real across: -1
    property real down: -1
    /// What the first column and the upper row have. Nobody gets too little.
    readonly property real firstWidth: portion(width - Look.gap, across < 0 ? workspace.across : across, 180)
    readonly property real firstHeight: portion(height - Look.gap, down < 0 ? workspace.down : down, 110)

    signal closeRequested(int session)
    signal claudeWanted
    signal everywhereRequested(string words)
    signal saveRequested(TerminalView view)
    signal helpRequested(TerminalView view, bool claude)
    signal pageRequested(url file)
    signal changesRequested(int session)
    signal readingWanted(int session)
    // From the page that stands here without a session.
    signal typed(string words)
    signal projectWanted
    signal readingAsked(int session, string account, string conversation, string folder)

    /// A session shows in this window from now on, and no longer here.
    function adopt(session: int, window: OwnWindow) {
        own[session] = window;
        own = Object.assign({}, own);
    }
    function disown(session: int) {
        delete own[session];
        own = Object.assign({}, own);
    }
    function place(index: int, count: int): rect {
        const column = count < 2 ? 0 : count === 3 ? Math.min(index, 1) : index % 2;
        const row = count === 3 ? (index === 2 ? 1 : 0) : count === 4 ? Math.floor(index / 2) : 0;
        const tall = count < 3 || (count === 3 && index === 0);
        const x = column * (firstWidth + Look.gap);
        const w = count < 2 ? width : column === 0 ? firstWidth : width - Look.gap - firstWidth;
        const h = tall ? height : row === 0 ? firstHeight : height - Look.gap - firstHeight;
        return Qt.rect(fromRight ? width - x - w : x, row * (firstHeight + Look.gap), w, h);
    }
    function portion(whole: real, share: real, least: real): real {
        const edge = Math.min(least, whole / 2);
        return Math.max(edge, Math.min(whole - edge, whole * share));
    }
    /// Goes to the session on that side of the one with the keyboard.
    function go(right: int, below: int) {
        const all = workspace.together;
        const middle = index => {
            const area = place(index, all.length);
            return Qt.point(area.x + area.width / 2, area.y + area.height / 2);
        };
        const from = all.indexOf(workspace.focused);
        if (from < 0)
            return;
        const here = place(from, all.length);
        const start = middle(from);
        let best = -1;
        let nearest = Infinity;
        for (let index = 0; index < all.length; ++index) {
            const area = place(index, all.length);
            const isThere = right > 0 ? area.x >= here.x + here.width : right < 0 ? area.x + area.width <= here.x : below > 0 ? area.y >= here.y + here.height : area.y + area.height <= here.y;
            // Straight ahead, not across a corner.
            const isBeside = right !== 0 ? area.y < here.y + here.height && here.y < area.y + area.height : area.x < here.x + here.width && here.x < area.x + area.width;
            const end = middle(index);
            const far = Math.hypot(end.x - start.x, end.y - start.y);
            if (index !== from && isThere && isBeside && far < nearest) {
                best = index;
                nearest = far;
            }
        }
        if (best >= 0)
            workspace.show(all[best]);
    }
    function keepLines() {
        workspace.setLines(across < 0 ? workspace.across : across, down < 0 ? workspace.down : down);
        across = -1;
        down = -1;
    }
    function panelOf(session: int): SessionPanel {
        for (let index = 0; index < panels.count; ++index) {
            const panel = panels.itemAt(index);
            if (panel && panel.itemId === session)
                return panel;
        }
        return null;
    }
    /// Puts words into the message of a session. Returns whether it could.
    function write(session: int, words: string): bool {
        workspace.show(session);
        return panelOf(session)?.write(words) ?? false;
    }
    /// The session at a point, or 0.
    function sessionAt(x: real, y: real): int {
        for (const session of workspace.shown) {
            const panel = panelOf(session);
            if (panel && x >= panel.x && x < panel.x + panel.width && y >= panel.y && y < panel.y + panel.height)
                return session;
        }
        return 0;
    }
    function takeFocus() {
        current = panelOf(workspace.focused);
        if (asked)
            return;
        if (current)
            current.takeFocus();
        else
            first.takeFocus();
    }

    objectName: "stage"

    readonly property int focused: workspace.focused
    onFocusedChanged: takeFocus()

    Repeater {
        id: panels

        model: stage.workspace.panes
        delegate: SessionPanel {
            id: panel

            readonly property int index_: stage.workspace.shown.indexOf(itemId)
            readonly property rect area: stage.place(Math.max(0, index_), stage.workspace.shown.length)

            readonly property OwnWindow own: stage.own[itemId] ?? null

            parent: own ? own.place : stage
            workspace: stage.workspace
            glass: own ? own.glass : stage.glass
            apart: own !== null
            moves: own !== null && !own.drops
            visible: own !== null || index_ >= 0
            x: own ? 0 : area.x
            y: own ? 0 : area.y
            width: own ? own.place.width : area.width
            height: own ? own.place.height : area.height
            onOwnChanged: if (own)
                own.panel = panel
            onCloseRequested: stage.closeRequested(itemId)
            onClaudeWanted: stage.claudeWanted()
            onEverywhereRequested: words => stage.everywhereRequested(words)
            onElsewhereRequested: (session, words, pattern) => {
                stage.workspace.show(session);
                stage.panelOf(session)?.findHere(words, pattern);
            }
            onSaveRequested: view => stage.saveRequested(view)
            onHelpRequested: (view, claude) => stage.helpRequested(view, claude)
            onPageRequested: file => stage.pageRequested(file)
            onChangesRequested: stage.changesRequested(itemId)
            onReadingWanted: stage.readingWanted(itemId)

            Rectangle {
                anchors.fill: parent
                visible: stage.target === panel.itemId
                radius: parent.radius
                color: "transparent"
                border.color: Look.focus
                border.width: 3
            }
        }
    }
    LineBetween {
        readonly property real start: stage.fromRight ? stage.width - stage.firstWidth - Look.gap : stage.firstWidth

        objectName: "acrossLine"
        upright: true
        visible: stage.workspace.shown.length > 1
        x: start
        width: Look.gap
        height: stage.height
        onMoved: to => {
            const first = (stage.fromRight ? stage.width - to : to) - Look.gap / 2;
            stage.across = Math.max(0, first / (stage.width - Look.gap));
        }
        onFinished: stage.keepLines()
        onEvened: {
            stage.across = 0.5;
            stage.keepLines();
        }
    }
    LineBetween {
        readonly property rect lower: stage.place(2, stage.workspace.shown.length)

        objectName: "downLine"
        upright: false
        visible: stage.workspace.shown.length > 2
        x: stage.workspace.shown.length === 3 ? lower.x : 0
        y: stage.firstHeight
        width: stage.workspace.shown.length === 3 ? lower.width : stage.width
        height: Look.gap
        onMoved: to => stage.down = Math.max(0, (to - Look.gap / 2) / (stage.height - Look.gap))
        onFinished: stage.keepLines()
        onEvened: {
            stage.down = 0.5;
            stage.keepLines();
        }
    }
    FirstPage {
        id: first

        LayoutMirroring.enabled: stage.fromRight
        LayoutMirroring.childrenInherit: true
        anchors.fill: parent
        visible: stage.workspace.shown.length === 0
        workspace: stage.workspace
        covered: stage.searching
        radius: Look.page
        color: Look.glass(Look.session, Look.sessionSolid, stage.glass.blurred)
        border.color: Look.edge
        onTyped: words => stage.typed(words)
        onProjectWanted: stage.projectWanted()
        onReadingAsked: (session, account, conversation, folder) => stage.readingAsked(session, account, conversation, folder)
    }
}
