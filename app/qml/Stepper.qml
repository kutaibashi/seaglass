import QtQuick
import Seaglass

/// A number with a step down and a step up. The keyboard reaches it as one thing.
Rectangle {
    id: stepper

    required property string name
    required property real value
    required property int smallest
    required property int largest

    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft

    signal picked(int value)

    function step(places: int) {
        // From 17.5, up is 18 and down is 17.
        const from = places > 0 ? Math.floor(value) : Math.ceil(value);
        const next = Math.max(smallest, Math.min(largest, from + places));
        if (next !== value)
            picked(next);
    }

    implicitWidth: row.implicitWidth + 6
    implicitHeight: 34
    radius: Look.control
    color: Look.button
    border.width: activeFocus ? 2 : 0
    border.color: Look.focus
    Accessible.role: Accessible.SpinBox
    Accessible.name: name + ": " + number.text
    Accessible.focusable: true
    Accessible.focused: activeFocus
    Accessible.onIncreaseAction: step(1)
    Accessible.onDecreaseAction: step(-1)
    Keys.onLeftPressed: step(fromRight ? 1 : -1)
    Keys.onRightPressed: step(fromRight ? -1 : 1)

    Row {
        id: row

        anchors.centerIn: parent

        IconButton {
            objectName: "less"
            height: 28
            enabled: stepper.value > stepper.smallest
            opacity: enabled ? 1 : 0.5
            ink: Look.text
            sign: "M2 7h10"
            text: qsTr("Smaller")
            onClicked: {
                stepper.forceActiveFocus();
                stepper.step(-1);
            }
        }
        Text {
            id: number

            objectName: "number"
            width: 44
            anchors.verticalCenter: parent.verticalCenter
            horizontalAlignment: Text.AlignHCenter
            color: Look.text
            text: Math.round(stepper.value * 10) / 10
        }
        IconButton {
            objectName: "more"
            height: 28
            enabled: stepper.value < stepper.largest
            opacity: enabled ? 1 : 0.5
            ink: Look.text
            sign: "M2 7h10M7 2v10"
            text: qsTr("Bigger")
            onClicked: {
                stepper.forceActiveFocus();
                stepper.step(1);
            }
        }
    }
}
