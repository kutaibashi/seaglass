import QtQuick
import QtQuick.Shapes
import Seaglass

/// The mark of the AI in a session, or a prompt where there is none.
Item {
    id: icon

    /// The command that starts it, or empty.
    required property string assistant
    /// Nothing happens there, so its mark is grey.
    property bool rests: false
    property color colour: Look.dim

    implicitWidth: 24
    implicitHeight: 24

    Image {
        objectName: "assistantPicture"
        anchors.fill: parent
        visible: icon.assistant !== ""
        source: visible ? "qrc:/assistants/" + icon.assistant + (Look.night ? "-night" : "-day") + (icon.rests ? "-rests" : "") + ".png" : ""
        sourceSize: Qt.size(Math.round(width * Screen.devicePixelRatio), Math.round(height * Screen.devicePixelRatio))
    }
    Shape {
        width: 24
        height: 24
        scale: icon.width / 24
        transformOrigin: Item.TopLeft
        visible: icon.assistant === ""
        preferredRendererType: Shape.CurveRenderer

        ShapePath {
            strokeColor: icon.colour
            strokeWidth: 2
            fillColor: "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin

            PathSvg {
                path: "M4 6l6 6-6 6M13 18h7"
            }
        }
    }
}
