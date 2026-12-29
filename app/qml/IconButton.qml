import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import Seaglass

/// A button with a drawn sign on it. Its text is for those who can't see it.
T.Button {
    id: button

    required property string sign
    property color ink: Look.dim

    implicitWidth: 32
    implicitHeight: 32
    // Typing goes on where it was.
    focusPolicy: Qt.NoFocus
    Accessible.name: text
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
    background: Rectangle {
        radius: Look.control
        color: Qt.alpha(button.ink, button.pressed ? 0.24 : button.hovered ? 0.14 : 0)
        border.width: button.activeFocus ? 2 : 0
        border.color: Look.focus
    }
    contentItem: Item {
        Shape {
            anchors.centerIn: parent
            width: 14
            height: 14
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: button.ink
                strokeWidth: 1.5
                fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                joinStyle: ShapePath.RoundJoin
                PathSvg {
                    path: button.sign
                }
            }
        }
    }
}
