import QtQuick
import Seaglass

/// A window for one session. Its panel moves here from the stage and back, so
/// nothing in it begins anew.
Window {
    id: own

    required property Workspace workspace
    required property int session
    /// It hangs from the upper edge of the screen and is hidden, not closed.
    property bool drops: false
    /// The panel of the session, once it is here.
    property SessionPanel panel: null
    readonly property alias place: place
    readonly property alias glass: glass

    /// The person wants to close the session itself.
    signal closeRequested
    /// Something that only the main window can do.
    signal elsewhereRequested(int act)

    function come(token: string) {
        visible = true;
        glass.raise(token);
        panel?.takeFocus();
    }
    function perform(act: int) {
        const field = activeFocusItem;
        switch (act) {
        case Workspace.Act.Bigger:
        case Workspace.Act.Smaller:
        case Workspace.Act.NormalSize:
            workspace.act(act);
            break;
        case Workspace.Act.Copy:
            if (field instanceof TextInput || field instanceof TextEdit)
                field.copy();
            break;
        case Workspace.Act.Paste:
            if (!field?.pastePictures?.() && (field instanceof TextInput || field instanceof TextEdit))
                field.paste();
            break;
        case Workspace.Act.Messages:
            panel?.toggleMessages();
            break;
        case Workspace.Act.Speak:
            speaking.begin(false, null);
            break;
        case Workspace.Act.Close:
            closeRequested();
            break;
        default:
            if (!panel?.view.perform(act))
                elsewhereRequested(act);
        }
    }

    objectName: "ownWindow"
    width: 900
    height: 620
    minimumWidth: 360
    minimumHeight: 200
    flags: Qt.Window | Qt.FramelessWindowHint
    color: "transparent"
    title: panel ? panel.view.title || panel.title : ""
    visible: !drops
    onPanelChanged: {
        if (!panel)
            return;
        panel.takeFocus();
    }
    onVisibleChanged: if (drops)
        workspace.setHidden(visible ? 0 : session)
    onActiveChanged: if (active)
        panel?.takeFocus()
    // Nothing stops: the session goes back to the others.
    onClosing: close => {
        close.accepted = false;
        if (drops) {
            visible = false;
            return;
        }
        workspace.setApart(session, false);
    }

    WindowKeys {
        id: keys

        anchors.fill: parent
        focus: true
        workspace: own.workspace
        onlyAsks: true
        onAsked: act => own.perform(act)

        Glass {
            id: glass

            hangs: own.drops
            night: Look.night
            anchors.fill: parent
            panels: [body]
        }
        Rectangle {
            id: body

            anchors.fill: parent
            radius: own.visibility === Window.Windowed ? Look.body : 0
            color: Look.glass(Look.side, Look.sideSolid, glass.blurred)
            border.color: Look.edge
        }
        Item {
            id: place

            anchors.fill: parent
            anchors.margins: Look.gap
        }
        SpeakBox {
            id: speaking

            LayoutMirroring.enabled: Application.layoutDirection === Qt.RightToLeft
            LayoutMirroring.childrenInherit: true
            workspace: own.workspace
            keys: keys
            session: own.panel?.view ?? null
        }
    }
}
