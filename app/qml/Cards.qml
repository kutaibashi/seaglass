pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// One of a few that is chosen by how it looks. For the keyboard it is as `Picker`.
Item {
    id: cards

    required property string name
    /// What there is: `value`, `text`, and what the card shows: `windows`, the colours
    /// of one window or of its two halves, or `sample`, a word in the font `family`.
    required property var choices
    required property var value

    readonly property int at: choices.findIndex(choice => choice.value === value)
    readonly property bool fromRight: Application.layoutDirection === Qt.RightToLeft
    /// The mouse chose, and needs no ring to be told where it is.
    property bool pressed: false

    signal picked(var value)

    function step(places: int) {
        pressed = false;
        const next = Math.max(0, Math.min(choices.length - 1, at + places));
        if (next !== at)
            picked(choices[next].value);
    }

    readonly property real each: (width - 12 * (choices.length - 1)) / choices.length

    implicitHeight: row.height
    Accessible.role: Accessible.ComboBox
    Accessible.name: name + ": " + (at >= 0 ? choices[at].text : "")
    Accessible.focusable: true
    Accessible.focused: activeFocus
    Accessible.onIncreaseAction: step(1)
    Accessible.onDecreaseAction: step(-1)
    onActiveFocusChanged: if (!activeFocus)
        pressed = false
    Keys.onLeftPressed: step(fromRight ? 1 : -1)
    Keys.onRightPressed: step(fromRight ? -1 : 1)

    Row {
        id: row

        spacing: 12

        Repeater {
            model: cards.choices
            delegate: Rectangle {
                id: choice

                required property int index
                required property var modelData
                readonly property bool isPicked: index === cards.at
                readonly property bool hasRing: isPicked && cards.activeFocus && !cards.pressed

                objectName: "choice"
                width: cards.each
                height: shown.height + 40
                radius: 8
                color: area.containsMouse ? Qt.alpha(Look.button, 0.45) : Qt.alpha(Look.button, 0)
                border.width: isPicked ? 2 : 0
                border.color: Look.focus
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.text
                Accessible.checkable: true
                Accessible.checked: isPicked
                Accessible.onPressAction: cards.picked(modelData.value)

                Behavior on color {
                    enabled: Look.moves

                    ColorAnimation {
                        duration: 110
                    }
                }
                // What has the keyboard has a second line around it.
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: -4
                    radius: 11
                    visible: choice.hasRing
                    color: "transparent"
                    border.width: 2
                    border.color: Look.focus
                }
                Item {
                    id: shown

                    readonly property var windows: choice.modelData.windows ?? []
                    readonly property real share: width / 160

                    x: 7
                    y: 7
                    width: parent.width - 14
                    height: windows.length > 0 ? Math.round(84 * share) : 58

                    Repeater {
                        model: shown.windows
                        delegate: Item {
                            id: half

                            required property int index
                            required property var modelData

                            // The second one lies over the end of the first.
                            x: index === 0 ? 0 : shown.width / 2
                            width: shown.width - x
                            height: shown.height
                            clip: index > 0

                            WindowPicture {
                                // In Arabic the sidebar is on the other side.
                                transform: Scale {
                                    xScale: cards.fromRight ? -shown.share : shown.share
                                    yScale: shown.share
                                }
                                x: cards.fromRight ? shown.width - half.x : -half.x
                                width: 160
                                height: 84
                                colours: half.modelData
                            }
                        }
                    }
                    Rectangle {
                        anchors.fill: parent
                        visible: shown.windows.length === 0
                        radius: 5
                        color: Look.session

                        Text {
                            anchors.centerIn: parent
                            color: Look.text
                            font.family: choice.modelData.family ?? Application.font.family
                            font.pixelSize: 25
                            text: choice.modelData.sample ?? ""
                        }
                    }
                }
                Text {
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 7
                    x: 4
                    width: parent.width - 8
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    color: choice.isPicked ? Look.text : Look.dim
                    font.pixelSize: 15
                    text: choice.modelData.text
                }
                MouseArea {
                    id: area

                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        cards.pressed = true;
                        cards.forceActiveFocus();
                        if (!choice.isPicked)
                            cards.picked(choice.modelData.value);
                    }
                }
            }
        }
    }
}
