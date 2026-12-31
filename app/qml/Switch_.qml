import QtQuick
import QtQuick.Templates as T
import Seaglass

/// Something that is on or off. Whoever uses it says when it has changed.
T.AbstractButton {
    id: control

    required property bool on

    implicitWidth: 46
    implicitHeight: 28
    // Whoever holds it knows the order.
    activeFocusOnTab: false
    Accessible.role: Accessible.CheckBox
    Accessible.checkable: true
    Accessible.checked: on
    Accessible.name: text
    Accessible.onPressAction: click()
    Accessible.onToggleAction: click()
    Keys.onReturnPressed: event => {
        if (!event.isAutoRepeat)
            click();
    }
    Keys.onEnterPressed: event => {
        if (!event.isAutoRepeat)
            click();
    }
    readonly property Fade near: Fade {
        to: control.hovered ? 1 : 0
    }

    Hand {}
    background: Rectangle {
        radius: height / 2
        color: control.on ? Look.focus : Look.button
        border.width: 1.5
        border.color: control.on ? Look.focus : Look.mix(Look.dim, Look.text, control.near.share)

        Behavior on color {
            enabled: Look.moves

            ColorAnimation {
                duration: 170
            }
        }
        Rectangle {
            anchors.fill: parent
            anchors.margins: -4
            radius: height / 2
            // Whoever pressed it knows where they are.
            visible: control.visualFocus
            color: "transparent"
            border.width: 2
            border.color: Look.focus
        }
        Rectangle {
            objectName: "knob"
            // On is where reading ends.
            x: control.on !== control.mirrored ? parent.width - width - 5 : 5
            anchors.verticalCenter: parent.verticalCenter
            // Under the finger it gives a little.
            width: control.down ? 22 : control.hovered ? 20 : 18
            height: 18
            radius: 9
            color: control.on ? Look.inkOnFocus : Look.dim

            Behavior on x {
                enabled: Look.moves

                NumberAnimation {
                    duration: 170
                    easing.type: Easing.OutCubic
                }
            }
            Behavior on width {
                enabled: Look.moves

                NumberAnimation {
                    duration: 110
                }
            }
        }
    }
}
