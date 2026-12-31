import QtQuick
import Seaglass

/// Begins to write down what is said, and ends it when it is pressed again. Held
/// down, it listens until it is let go. That is the same as with the keys.
IconButton {
    id: button

    required property Workspace workspace
    /// Where the text goes.
    required property Item into
    readonly property bool wanted: workspace.extras.includes("voice")
    readonly property bool listens: into !== null && Speaking.into === into
    /// The mouse has it, which says more than a click.
    property bool held: false

    visible: wanted
    ink: listens ? Look.focus : Look.dim
    wide: listens ? 2 : 1.5
    sign: "M7 1a2 2 0 0 0-2 2v3.5a2 2 0 0 0 4 0V3a2 2 0 0 0-2-2zM2.8 6.3a4.2 4.2 0 0 0 8.4 0M7 10.5v2.5M4.8 13h4.4"
    text: listens ? qsTr("Stop and write it down") : qsTr("Type by speaking")
    onPressed: {
        held = true;
        Speaking.pressed(into);
    }
    onReleased: Speaking.released()
    onCanceled: {
        held = false;
        Speaking.released();
    }
    onClicked: {
        // From the keyboard or a screen reader.
        if (!held) {
            Speaking.pressed(into);
            Speaking.released();
        }
        held = false;
    }
}
