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
    background: Rectangle {
        radius: height / 2
        color: control.on ? Look.focus : Look.button
        border.width: 1.5
        border.color: control.on ? Look.focus : Look.dim

        Rectangle {
            anchors.fill: parent
            anchors.margins: -4
            radius: height / 2
            visible: control.activeFocus
            color: "transparent"
            border.width: 2
            border.color: Look.focus
        }
        Rectangle {
            // On is where reading ends.
            x: control.on !== control.mirrored ? parent.width - width - 5 : 5
            anchors.verticalCenter: parent.verticalCenter
            width: 18
            height: 18
            radius: 9
            color: control.on ? Look.inkOnFocus : Look.dim
        }
    }
}
