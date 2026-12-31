import QtQuick
import Seaglass

/// The picture behind `[Image #1]`, while the mouse rests on these words.
Rectangle {
    id: tip

    required property TerminalView view
    required property Workspace workspace
    /// The room there is for it, where it may lie anywhere.
    required property rect room
    /// Where the words are, seen from there.
    required property rect words
    readonly property int number: view.pointedPicture

    objectName: "pictureTip"
    visible: recent.picture !== "" && picture.status === Image.Ready
    width: picture.width + 12
    height: picture.height + 12
    x: Math.max(room.x, Math.min(words.x, room.x + room.width - width))
    // Above the words if it fits there, or else below them.
    y: words.y - height - 6 >= room.y ? words.y - height - 6 : Math.min(words.y + words.height + 6, room.y + room.height - height)
    radius: Look.control
    color: Look.notice
    border.color: Look.rim

    onNumberChanged: {
        recent.forget();
        if (number > 0)
            rest.restart();
        else
            rest.stop();
    }

    Recent {
        id: recent

        workspace: tip.workspace
    }
    Timer {
        id: rest

        interval: 300
        onTriggered: recent.find(tip.view.session, tip.number)
    }
    Image {
        id: picture

        readonly property real share: status !== Image.Ready ? 0 : Math.min(1, Math.min(560, tip.room.width - 12) / implicitWidth, Math.min(420, tip.room.height * 0.7) / implicitHeight)

        objectName: "pictureShown"
        x: 6
        y: 6
        width: Math.round(implicitWidth * share)
        height: Math.round(implicitHeight * share)
        asynchronous: true
        cache: false
        fillMode: Image.PreserveAspectFit
        mipmap: true
        source: recent.picture
        Accessible.role: Accessible.Graphic
        Accessible.name: qsTr("Picture %1").arg(tip.number)
    }
}
