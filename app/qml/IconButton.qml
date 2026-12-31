import QtQuick
import QtQuick.Shapes
import QtQuick.Templates as T
import Seaglass

/// A button with a drawn sign on it. Its text is for those who can't see it.
T.Button {
    id: button

    required property string sign
    property color ink: Look.dim
    property real wide: 1.5
    /// How far the sign turns under the mouse. It looks the same there.
    property real turns: 0

    implicitWidth: 32
    implicitHeight: 32
    // Typing goes on where it was.
    focusPolicy: Qt.NoFocus
    Accessible.name: text
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()
    background: Ground {
        id: ground

        over: button.hovered
        down: button.pressed
        ink: button.ink
        light: 0.14
        deep: 0.24
        border.width: button.activeFocus ? 2 : 0
        border.color: Look.focus
    }

    Hand {}
    contentItem: Item {
        Shape {
            anchors.centerIn: parent
            width: 14
            height: 14
            rotation: button.turns * Math.min(1, ground.share / ground.light)
            // It gives a little under a press.
            scale: button.pressed ? 0.88 : 1
            preferredRendererType: Shape.CurveRenderer
            Behavior on scale {
                enabled: Look.moves

                NumberAnimation {
                    duration: 80
                }
            }
            ShapePath {
                strokeColor: Look.mix(button.ink, Look.text, Math.min(1, ground.share / ground.light))
                strokeWidth: button.wide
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
