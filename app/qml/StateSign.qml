import QtQuick
import QtQuick.Shapes
import Seaglass

/// The sign for how a session stands. One that needs the person says so in
/// words, and a quiet one says nothing, so neither has a sign.
Item {
    id: sign

    required property int state_
    property color colour: Look.dim
    readonly property string path: {
        switch (state_) {
        case Workspace.State.Working:
            return "M8.5 2a6.5 6.5 0 1 1-6.5 6.5";
        case Workspace.State.Finished:
            return "M2 9l4.5 4.5L15 4";
        case Workspace.State.Failed:
            return "M3 3l11 11M14 3 3 14";
        default:
            return "";
        }
    }

    visible: path !== ""
    implicitWidth: 17
    implicitHeight: 17

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: sign.colour
            strokeWidth: 2.4
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: sign.path
            }
        }
    }
}
