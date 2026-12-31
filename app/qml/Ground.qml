import QtQuick
import Seaglass

/// The ground of what can be pressed: it answers the mouse, everywhere alike.
Rectangle {
    id: ground

    property bool over: false
    property bool down: false
    /// The colour that comes, and what it lies on.
    required property color ink
    property color base: "transparent"
    /// How much of it is there without the mouse, with it, and under a press.
    property real rest: 0
    property real light: 1
    property real deep: light
    readonly property alias share: fade.share

    radius: Look.control
    color: base.a > 0 ? Look.mix(base, ink, share) : Qt.alpha(ink, share)

    readonly property Fade fade: Fade {
        id: fade

        to: ground.down ? ground.deep : ground.over ? ground.light : ground.rest
    }
}
