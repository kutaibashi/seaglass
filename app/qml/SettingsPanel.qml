pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// The settings, over everything else. Each one stands in the settings file and
/// counts as soon as it is changed.
Item {
    id: panel

    required property Workspace workspace
    /// What of the window lies above the panel.
    property real above: 0
    /// The groups, as they stand at the side.
    readonly property var groups: [qsTr("Look"), qsTr("Text and language"), qsTr("Sessions"), "Claude", qsTr("New to terminals"), qsTr("Advanced"), qsTr("Shortcuts")]
    readonly property int keysGroup: 6
    property int group: 0
    /// What the person looks for.
    readonly property string wanted: field.text.trim()
    /// There is room for the groups at the side.
    readonly property bool wide: card.width >= 680
    /// All groups stand below each other, or those that have what is wanted.
    readonly property bool together: !wide || wanted !== ""
    /// The shortcuts lie over the settings, in a narrow window.
    property bool keysOver: false
    readonly property bool keysShown: wide ? group === keysGroup && wanted === "" : keysOver
    /// What had the keyboard last.
    property Item last: field
    /// They are off until the person turns them on.
    readonly property var advanced: [
        {
            setting: "copy_on_select",
            text: qsTr("Copy as soon as you select"),
            note: qsTr("What you select with the mouse replaces what was copied before")
        },
        {
            setting: "command_on_top",
            text: qsTr("Keep the command above its long output"),
            note: qsTr("A click on it goes up to where it was typed")
        },
        {
            setting: "fold_output",
            text: qsTr("Fold and filter the output"),
            note: qsTr("%1 lists the commands with their output folded, and finds lines in it").arg(panel.workspace.keysOf(Workspace.Act.Fold))
        },
        {
            setting: "hints",
            text: qsTr("Letters on paths and links"),
            note: qsTr("%1 shows them. A letter copies, and with Shift it opens").arg(panel.workspace.keysOf(Workspace.Act.Hints))
        },
        {
            setting: "row_details",
            text: qsTr("Last printed line in the sidebar"),
            note: qsTr("Below each session")
        },
        {
            setting: "tray",
            text: qsTr("A sign beside the clock"),
            note: qsTr("It says who waits for you, and a click leads there")
        },
        {
            setting: "more_windows",
            text: qsTr("Sessions in their own windows"),
            note: qsTr("From the menu of a session in the sidebar")
        },
        {
            setting: "drop_down",
            text: qsTr("One key brings a session down from the top"),
            note: Look.onWindows ? qsTr("The key is Windows+F12. It works while the program runs.") : qsTr("The desktop asks you for the key. It works while the program runs.")
        },
        {
            setting: "fixes",
            text: qsTr("Help after common mistakes"),
            note: qsTr("Fixed rules, without AI. Tab puts the line at the prompt, and nothing runs by itself.")
        },
        {
            setting: "sessions_from_inside",
            text: qsTr("Let Claude open sessions"),
            note: qsTr("Programs in a session can open another one, show you a page or tell you something. They learn how from %1").arg(panel.workspace.isolated("seaglass --help"))
        },
        {
            setting: "command_box",
            text: qsTr("Write commands in a box"),
            note: qsTr("It suggests what you ran before and the files there, while Bash waits for a command. Programs have the session for themselves.")
        },
        {
            setting: "ai",
            text: qsTr("A helper with AI"),
            note: qsTr("From the menu of a session. It explains what a command said or finds one, with your own key or a model on this computer. You see what is sent, and it never runs anything.")
        }
    ]

    signal closed
    signal claudeWanted
    /// Something would be deleted. The words are functions.
    signal asked(var what, var yes, var then)

    function open() {
        if (visible) {
            close();
            return;
        }
        visible = true;
        choose(0);
        last = field;
        takeFocus();
        if (workspace.animates())
            appear.restart();
    }
    function close() {
        if (!visible)
            return;
        visible = false;
        closed();
    }
    function takeFocus() {
        (last.visible ? last : field).forceActiveFocus();
    }
    function choose(at: int) {
        field.text = "";
        keysOver = false;
        group = at;
        page.contentY = 0;
    }
    function showKeys() {
        if (wide)
            choose(keysGroup);
        else
            keysOver = true;
        keysPage.begin();
    }
    /// Everything the keyboard reaches, in order.
    function stops(): var {
        const found = [field];
        if (wide)
            found.push(names);
        if (keysShown) {
            found.push(keysPage);
        } else {
            for (const one of Array.from(rows.children)) {
                if (!(one as Group)?.visible)
                    continue;
                for (const child of Array.from(one.children)) {
                    const setting = child as Setting;
                    if (setting?.visible)
                        found.push(setting.control);
                }
            }
        }
        return [...found, done];
    }
    /// The arrows go past the groups, which have their own use for them.
    function step(places: int, byArrow: bool) {
        const all = stops().filter(stop => !byArrow || stop !== names);
        const at = all.findIndex(stop => stop.activeFocus);
        all[(at + places + all.length) % all.length].forceActiveFocus();
    }
    function change(name: string, value: var) {
        workspace.changeSetting(name, typeof value === "string" ? JSON.stringify(value) : String(value));
    }
    function reveal(item: Item) {
        last = item;
        if (item === field || item === names || item === done) {
            if (header.scrolls)
                page.contentY = 0;
        } else if (item !== keysPage) {
            const top = item.mapToItem(rows, 0, 0).y + rows.y;
            page.contentY = Math.max(0, Math.min(page.contentHeight - page.height, Math.min(top - 30, Math.max(page.contentY, top + item.height + 30 - page.height))));
        }
    }
    function revealAgain() {
        if (last.visible && last.activeFocus)
            reveal(last);
    }

    objectName: "settings"
    visible: false
    onWantedChanged: page.contentY = 0
    onWideChanged: if (visible)
        Qt.callLater(takeFocus)
    Window.onActiveFocusItemChanged: {
        const stop = visible ? stops().find(stop => stop.activeFocus) : undefined;
        if (stop)
            reveal(stop);
    }
    Keys.onEscapePressed: close()
    Keys.onTabPressed: step(1, false)
    Keys.onBacktabPressed: step(-1, false)
    Keys.onDownPressed: step(1, true)
    Keys.onUpPressed: step(-1, true)
    Keys.onPressed: event => {
        // The keys of the window still count.
        if (event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) {
            event.accepted = false;
            return;
        }
        event.accepted = true;
        // Who types looks for a setting.
        const letter = event.text;
        if (letter.trim() === "" || letter < " " || letter === "\x7f" || field.activeFocus)
            return;
        field.forceActiveFocus();
        field.insert(field.length, letter);
    }

    NumberAnimation {
        id: appear

        target: panel
        property: "opacity"
        from: 0
        to: 1
        duration: 110
    }
    // What lies behind waits, only the bar still answers.
    Veil {
        anchors.topMargin: -panel.above
    }
    // A press beside it closes it and does nothing else.
    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.AllButtons
        onPressed: panel.close()
        onWheel: wheel => wheel.accepted = true
    }

    /// Settings that belong together. They have a heading where others stand
    /// above or below them.
    component Group: Column {
        id: group

        required property int itemId
        readonly property string heading: panel.groups[itemId]
        readonly property bool any: Array.from(children).some(child => (child as Setting)?.fits === true)

        objectName: "settingsGroup"
        width: parent.width
        visible: panel.together ? any : panel.group === itemId

        Text {
            width: parent.width
            height: 44
            visible: panel.together
            horizontalAlignment: Text.AlignLeft
            verticalAlignment: Text.AlignBottom
            bottomPadding: 4
            color: Look.dim
            font.pixelSize: 15
            text: group.heading
        }
    }
    /// A setting: its word, what it does, and what changes it.
    component Setting: Item {
        id: setting

        required property string text
        property string note
        property Item control
        readonly property bool fits: panel.wanted === "" || panel.workspace.fits(panel.wanted, [text, note, (parent as Group)?.heading ?? ""].join(" "))
        /// Too narrow for both beside each other.
        readonly property bool stacked: control && width - control.width < 190

        default property alias content: place.data

        visible: fits
        width: parent?.width ?? 0
        height: Math.max(56, stacked ? words.height + place.height + 24 : Math.max(words.height, place.height) + 20)

        Column {
            id: words

            anchors.left: parent.left
            y: setting.stacked ? 8 : (parent.height - height) / 2
            width: setting.stacked ? parent.width : parent.width - place.width - 24
            spacing: 2

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.text
                text: setting.text
            }
            Text {
                width: parent.width
                visible: text !== ""
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.dim
                font.pixelSize: 15
                text: setting.note
            }
        }
        Item {
            id: place

            // Below the words it stands where they begin.
            x: setting.stacked !== (Application.layoutDirection === Qt.RightToLeft) ? 0 : parent.width - width
            y: setting.stacked ? words.y + words.height + 8 : (parent.height - height) / 2
            width: childrenRect.width
            height: childrenRect.height
        }
    }
    component Toggle: Setting {
        id: toggle

        required property string key
        required property bool on

        signal turned

        control: lever

        Switch_ {
            id: lever

            objectName: toggle.key
            text: toggle.text
            on: toggle.on
            onClicked: toggle.turned()
        }
    }

    Rectangle {
        id: card

        objectName: "settingsCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Look.gap, 900)
        // Always the same, whatever stands in it.
        height: Math.min(parent.height - 2 * Look.gap, 540)
        radius: Look.page
        // It lies over text, which must not shine through.
        color: Look.notice
        border.color: Look.edge
        clip: header.scrolls
        Accessible.role: Accessible.Dialog
        Accessible.name: qsTr("Settings")

        MouseArea {
            anchors.fill: parent
            acceptedButtons: Qt.AllButtons
        }
        Item {
            id: side

            anchors.left: parent.left
            width: panel.wide ? 212 : 0
            height: parent.height
            visible: panel.wide

            Text {
                x: 24
                y: 18
                width: parent.width - 48
                horizontalAlignment: Text.AlignLeft
                color: Look.text
                font.pixelSize: 18
                font.weight: Font.DemiBold
                text: qsTr("Settings")
            }
            // The keyboard reaches it as one thing, and Up and Down choose.
            Column {
                id: names

                /// The mouse chose, and needs no ring to be told where it is.
                property bool pressed: false

                function step(places: int) {
                    pressed = false;
                    panel.choose((panel.group + places + panel.groups.length) % panel.groups.length);
                }

                objectName: "groupNames"
                x: 12
                y: 62
                width: parent.width - 24
                spacing: 2
                Accessible.role: Accessible.PageTabList
                Accessible.name: qsTr("Groups of settings")
                Accessible.focusable: true
                Accessible.focused: activeFocus
                onActiveFocusChanged: if (!activeFocus)
                    pressed = false
                Keys.onUpPressed: step(-1)
                Keys.onDownPressed: step(1)
                Keys.onReturnPressed: panel.step(1, false)
                Keys.onEnterPressed: panel.step(1, false)

                Repeater {
                    model: panel.groups
                    delegate: Rectangle {
                        id: entry

                        required property int index
                        required property string modelData
                        readonly property int itemId: index
                        readonly property bool isCurrent: !panel.together && index === panel.group

                        objectName: "groupName"
                        width: names.width
                        height: 38
                        radius: Look.control
                        color: isCurrent ? Look.button : area.containsMouse ? Qt.alpha(Look.button, 0.5) : "transparent"
                        border.width: names.activeFocus && !names.pressed && index === panel.group ? 2 : 0
                        border.color: Look.focus
                        Accessible.role: Accessible.PageTab
                        Accessible.name: modelData
                        Accessible.selected: isCurrent
                        Accessible.onPressAction: panel.choose(index)

                        Text {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            horizontalAlignment: Text.AlignLeft
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            color: entry.isCurrent ? Look.text : Look.dim
                            text: entry.modelData
                        }
                        MouseArea {
                            id: area

                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onPressed: {
                                panel.choose(entry.index);
                                names.pressed = true;
                                names.forceActiveFocus();
                            }
                        }
                    }
                }
            }
            Rectangle {
                anchors.right: parent.right
                y: 1
                width: 1
                height: parent.height - 2
                color: Look.edge
            }
        }
        Item {
            id: header

            /// Too low for a header that stays.
            readonly property bool scrolls: card.height < 300

            z: 1
            anchors.left: side.right
            anchors.right: parent.right
            y: scrolls ? -page.contentY : 0
            height: 60
            visible: panel.wide || !panel.keysOver

            Rectangle {
                anchors.left: parent.left
                anchors.right: done.left
                anchors.leftMargin: 24
                anchors.rightMargin: 12
                anchors.verticalCenter: parent.verticalCenter
                height: 36
                radius: Look.control
                color: Look.button
                border.width: field.activeFocus ? 2 : 1
                border.color: field.activeFocus ? Look.focus : Look.edge

                TextInput {
                    id: field

                    objectName: "settingWanted"
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    verticalAlignment: TextInput.AlignVCenter
                    clip: true
                    selectByMouse: true
                    maximumLength: 100
                    color: Look.text
                    selectionColor: Look.focus
                    selectedTextColor: Look.inkOnFocus
                    Accessible.name: hint.text
                    Keys.onEscapePressed: event => {
                        if (text === "")
                            event.accepted = false;
                        else
                            text = "";
                    }
                    Keys.onReturnPressed: panel.step(1, true)
                    Keys.onEnterPressed: panel.step(1, true)
                }
                Text {
                    id: hint

                    anchors.fill: field
                    visible: field.text === "" && field.preeditText === ""
                    horizontalAlignment: Text.AlignLeft
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                    color: Look.dim
                    text: qsTr("Find a setting")
                }
            }
            IconButton {
                id: done

                objectName: "closeSettings"
                anchors.right: parent.right
                anchors.rightMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                implicitWidth: 36
                implicitHeight: 36
                sign: "M2 2l10 10M12 2l-10 10"
                text: qsTr("Close")
                onClicked: panel.close()
            }
        }
        // Below what scrolls, so that it can't be out of sight.
        Text {
            id: note

            readonly property real room: visible ? height + 24 : 0
            /// It leaves half of the panel to the settings.
            readonly property real most: card.height / 2 - 24

            objectName: "settingsNote"
            anchors.left: side.right
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.leftMargin: 24
            anchors.rightMargin: 24
            anchors.bottomMargin: 12
            visible: panel.workspace.notices.length > 0
            horizontalAlignment: Text.AlignLeft
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            elide: Text.ElideRight
            maximumLineCount: Math.max(1, Math.floor(most / metrics.lineSpacing))
            color: Look.failed
            font.pixelSize: 15
            text: panel.workspace.notices.join("\n")

            FontMetrics {
                id: metrics

                font: note.font
            }
        }
        Rectangle {
            anchors.left: side.right
            anchors.right: parent.right
            anchors.rightMargin: 1
            y: page.y + page.height
            height: 1
            visible: note.visible
            color: Look.edge
        }
        Flickable {
            id: page

            objectName: "settingsPage"
            anchors.left: side.right
            anchors.right: parent.right
            anchors.top: header.scrolls ? parent.top : header.bottom
            anchors.bottom: parent.bottom
            anchors.leftMargin: 1
            anchors.rightMargin: 1
            anchors.topMargin: header.scrolls ? 1 : 0
            anchors.bottomMargin: 1 + note.room
            contentHeight: rows.y + rows.height + 20
            // The window may have become smaller, or its text longer. The
            // rows of another group have their places only with the next frame.
            onHeightChanged: Qt.callLater(panel.revealAgain)
            onContentHeightChanged: Qt.callLater(panel.revealAgain)
            clip: true
            visible: !panel.keysShown
            boundsBehavior: Flickable.StopAtBounds

            Column {
                id: rows

                x: 24
                y: header.scrolls ? header.height : 0
                width: page.width - 48

                Group {
                    itemId: 0

                    Setting {
                        text: qsTr("Day and night")
                        control: theme

                        Picker {
                            id: theme

                            objectName: "theme"
                            name: qsTr("Day and night")
                            choices: [
                                {
                                    value: "system",
                                    text: qsTr("As the system")
                                },
                                {
                                    value: "day",
                                    text: qsTr("Day")
                                },
                                {
                                    value: "night",
                                    text: qsTr("Night")
                                }
                            ]
                            value: panel.workspace.theme === Workspace.Theme.Day ? "day" : panel.workspace.theme === Workspace.Theme.Night ? "night" : "system"
                            onPicked: value => panel.change("theme", value)
                        }
                    }
                    Setting {
                        text: qsTr("Glass")
                        note: qsTr("Its colour, by day and at night")
                        control: tint

                        Picker {
                            id: tint

                            objectName: "tint"
                            name: qsTr("Glass")
                            choices: [
                                {
                                    value: "smoke",
                                    text: qsTr("Smoke")
                                },
                                {
                                    value: "blue",
                                    text: qsTr("Blue")
                                },
                                {
                                    value: "teal",
                                    text: qsTr("Teal")
                                }
                            ]
                            value: choices[panel.workspace.tint].value
                            onPicked: value => panel.change("glass", value)
                        }
                    }
                    Setting {
                        text: Look.night ? qsTr("Colours at night") : qsTr("Colours by day")
                        note: Look.onWindows ? qsTr("Of sessions. Every colour stays readable.") : qsTr("Of sessions, also those from Konsole. Every colour stays readable.")
                        control: colours

                        Chooser {
                            id: colours

                            objectName: "colours"
                            name: Look.night ? qsTr("Colours at night") : qsTr("Colours by day")
                            // Looked up again whenever the panel opens.
                            choices: panel.visible ? panel.workspace.colourChoices(Look.night) : []
                            value: Look.night ? panel.workspace.nightColours : panel.workspace.dayColours
                            onPicked: value => panel.change(Look.night ? "night_colours" : "day_colours", value)
                        }
                    }
                    Toggle {
                        key: "solid"
                        text: qsTr("Solid panels")
                        note: qsTr("Nothing shines through them")
                        on: panel.workspace.solidPanels
                        onTurned: panel.change("solid_panels", !on)
                    }
                }
                Group {
                    itemId: 1

                    Setting {
                        text: qsTr("Language")
                        control: language

                        Picker {
                            id: language

                            objectName: "language"
                            name: qsTr("Language")
                            // Each language is called what its speakers call it.
                            choices: [
                                {
                                    value: "system",
                                    text: qsTr("As the system")
                                },
                                {
                                    value: "ar",
                                    text: "العربية"
                                },
                                {
                                    value: "en",
                                    text: "English"
                                }
                            ]
                            value: panel.workspace.language
                            onPicked: value => panel.change("language", value)
                        }
                    }
                    Setting {
                        text: qsTr("Text size")
                        control: size

                        Stepper {
                            id: size

                            objectName: "size"
                            name: qsTr("Text size")
                            smallest: 6
                            largest: 72
                            value: panel.workspace.textSize
                            onPicked: value => panel.change("text_size", value)
                        }
                    }
                    Setting {
                        text: qsTr("Arabic letters")
                        note: qsTr("In sessions, replies and messages")
                        control: letters

                        Picker {
                            id: letters

                            objectName: "letters"
                            name: qsTr("Arabic letters")
                            choices: [
                                {
                                    value: "plex",
                                    text: qsTr("Modern"),
                                    family: "IBM Plex Sans Arabic"
                                },
                                {
                                    value: "naskh",
                                    text: qsTr("Naskh"),
                                    family: "Noto Naskh Arabic"
                                }
                            ]
                            value: panel.workspace.naskh ? "naskh" : "plex"
                            onPicked: value => panel.change("arabic_font", value)
                        }
                    }
                    Setting {
                        text: qsTr("Latin letters")
                        note: qsTr("In sessions. Only fonts whose letters are all equally wide")
                        control: latin

                        Chooser {
                            id: latin

                            objectName: "latin"
                            name: qsTr("Latin letters")
                            choices: panel.visible ? panel.workspace.latinFonts().map(font => ({
                                        value: font,
                                        text: font,
                                        family: font
                                    })) : []
                            value: panel.workspace.latinFont
                            onPicked: value => panel.change("latin_font", value)
                        }
                    }
                    Setting {
                        text: qsTr("Space between lines")
                        control: space

                        Picker {
                            id: space

                            objectName: "space"
                            name: qsTr("Space between lines")
                            choices: [
                                {
                                    value: 1.2,
                                    text: qsTr("Small")
                                },
                                {
                                    value: 1.45,
                                    text: qsTr("Usual")
                                },
                                {
                                    value: 1.7,
                                    text: qsTr("Large")
                                }
                            ]
                            value: panel.workspace.lineSpace
                            onPicked: value => panel.change("line_space", value)
                        }
                    }
                    Toggle {
                        key: "arrows"
                        text: qsTr("Arrow keys follow the text")
                        note: qsTr("Left always goes left, also in Arabic")
                        on: panel.workspace.arrowsFollowText
                        onTurned: panel.change("arrows_follow_text", !on)
                    }
                }
                Group {
                    itemId: 2

                    Toggle {
                        key: "alerts"
                        text: qsTr("Alerts")
                        note: qsTr("When a session out of sight needs you or has finished")
                        on: panel.workspace.alerts
                        onTurned: panel.change("alerts", !on)
                    }
                    Toggle {
                        key: "keepRunning"
                        text: qsTr("Sessions go on when the window closes")
                        note: qsTr("What runs is there again when it opens")
                        on: panel.workspace.keepRunning
                        onTurned: panel.change("keep_running", !on)
                    }
                    Toggle {
                        key: "output"
                        text: qsTr("Keep the output of sessions")
                        note: qsTr("For 14 days, so that it is there after a restart")
                        on: panel.workspace.keepOutput
                        onTurned: {
                            if (on)
                                panel.asked(() => qsTr("The output of all sessions that was kept is deleted. What is on the screen stays."), () => qsTr("Delete and stop keeping"), () => panel.change("keep_output", false));
                            else
                                panel.change("keep_output", true);
                        }
                    }
                    Setting {
                        text: qsTr("Lines you can scroll back")
                        note: qsTr("In each session, about. Many lines take much memory.")
                        control: lines

                        Picker {
                            id: lines

                            objectName: "lines"
                            name: qsTr("Lines you can scroll back")
                            choices: [2000, 14000, 50000, 200000].map(lines => ({
                                        value: lines,
                                        text: String(lines).replace(/000$/, ",000")
                                    }))
                            value: panel.workspace.scrollback
                            onPicked: value => panel.change("scrollback", value)
                        }
                    }
                    Setting {
                        text: qsTr("Commands in the search")
                        note: qsTr("What you ran is remembered, except what begins with a space")
                        control: clear

                        Choice {
                            id: clear

                            objectName: "clearSearch"
                            activeFocusOnTab: false
                            text: qsTr("Clear…")
                            Accessible.name: qsTr("Clear the search…")
                            onClicked: panel.asked(() => qsTr("The search forgets all commands. Conversations stay, because Claude Code keeps them itself."), () => qsTr("Forget the commands"), () => panel.workspace.clearSearch())
                        }
                    }
                }
                Group {
                    itemId: 3

                    Toggle {
                        key: "awake"
                        text: qsTr("Stay awake while Claude works")
                        note: qsTr("The computer does not go to sleep by itself during a reply")
                        on: panel.workspace.stayAwake
                        onTurned: panel.change("stay_awake", !on)
                    }
                    Toggle {
                        key: "limitsSwitch"
                        text: qsTr("Show Claude's limits")
                        note: qsTr("What is used of them, and when a conversation is nearly full")
                        on: panel.workspace.claudeLimits
                        onTurned: panel.change("claude_limits", !on)
                    }
                    Toggle {
                        key: "awaySwitch"
                        text: qsTr("Say what happened while you were away")
                        note: qsTr("After a minute or more, a session where something ended tells it when you come back")
                        on: panel.workspace.tellAway
                        onTurned: panel.change("tell_away", !on)
                    }
                    Toggle {
                        key: "press_answers"
                        text: qsTr("Press Claude's answers with the mouse")
                        note: qsTr("The answers below a question become rows. A press types its number, as the key does, and nothing more.")
                        on: panel.workspace.extras.includes(key)
                        onTurned: panel.change(key, !on)
                    }
                }
                Group {
                    itemId: 4

                    Repeater {
                        model: [
                            {
                                setting: "guide",
                                text: qsTr("Say what is going on"),
                                note: qsTr("A line at the foot of each session explains the command you type, errors, and how to leave a program. What you know by now is no longer explained.")
                            },
                            {
                                setting: "careful",
                                text: qsTr("Ask before what can't be undone"),
                                note: qsTr("Commands that delete files for good wait until you have said yes. It knows many of them, but not all.")
                            },
                            {
                                setting: "easy_copy",
                                text: qsTr("Copy with Ctrl+C, paste with Ctrl+V"),
                                note: qsTr("When nothing is selected, Ctrl+C stops the program")
                            },
                            {
                                setting: "tasks",
                                text: qsTr("Tasks in the search"),
                                note: qsTr("Say what you want to do, such as \"unpack a zip file\". The command is put at the prompt, and never run.")
                            }
                        ]
                        delegate: Toggle {
                            required property var modelData

                            key: modelData.setting
                            text: modelData.text
                            note: modelData.note
                            on: panel.workspace.extras.includes(key)
                            onTurned: panel.change(key, !on)
                        }
                    }
                    Setting {
                        text: qsTr("Practice")
                        note: qsTr("Ten small lessons in a folder of its own, with made-up files. The line that says what is going on is turned on for them.")
                        control: practise

                        Choice {
                            id: practise

                            objectName: "practise"
                            activeFocusOnTab: false
                            text: qsTr("Practise")
                            onClicked: {
                                panel.workspace.practise();
                                panel.close();
                            }
                        }
                    }
                    Setting {
                        text: qsTr("First steps with Claude Code")
                        note: qsTr("Install it, choose a folder, and start")
                        control: claudeSteps

                        Choice {
                            id: claudeSteps

                            objectName: "claudeSteps"
                            activeFocusOnTab: false
                            text: qsTr("Show")
                            onClicked: {
                                panel.close();
                                panel.claudeWanted();
                            }
                        }
                    }
                    Setting {
                        text: qsTr("Begin again")
                        note: qsTr("Everything is explained as on the first day")
                        control: again

                        Choice {
                            id: again

                            objectName: "forgetLearned"
                            activeFocusOnTab: false
                            text: qsTr("Explain all")
                            onClicked: panel.workspace.forgetLearned()
                        }
                    }
                }
                Group {
                    itemId: 5

                    Repeater {
                        model: panel.advanced
                        delegate: Toggle {
                            required property var modelData

                            key: modelData.setting
                            text: modelData.text
                            note: modelData.note
                            on: panel.workspace.extras.includes(key)
                            onTurned: panel.change(key, !on)
                        }
                    }
                    Setting {
                        text: qsTr("Settings file")
                        note: qsTr("Everything here also stands there, as text")
                        control: file

                        Choice {
                            id: file

                            objectName: "openSettingsFile"
                            activeFocusOnTab: false
                            text: qsTr("Open")
                            Accessible.name: qsTr("Open the settings file")
                            onClicked: {
                                panel.workspace.openSettingsFile();
                                panel.close();
                            }
                        }
                    }
                }
                Group {
                    itemId: 6

                    Setting {
                        text: qsTr("Shortcuts")
                        note: qsTr("What the keys do")
                        control: shortcuts

                        Choice {
                            id: shortcuts

                            objectName: "openShortcuts"
                            activeFocusOnTab: false
                            text: qsTr("Change…")
                            Accessible.name: qsTr("Change the shortcuts…")
                            onClicked: panel.showKeys()
                        }
                    }
                }
            }
            Text {
                objectName: "noSetting"
                x: 24
                y: rows.y + 12
                width: rows.width
                visible: panel.wanted !== "" && !Array.from(rows.children).some(group => (group as Group)?.any)
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: Look.dim
                text: qsTr("No setting has these words.")
            }
        }
        ShortcutsPage {
            id: keysPage

            objectName: "shortcutsPage"
            anchors.left: side.right
            anchors.right: parent.right
            anchors.top: panel.wide ? header.bottom : parent.top
            anchors.bottom: parent.bottom
            anchors.margins: 1
            anchors.bottomMargin: 1 + note.room
            visible: panel.keysShown
            over: !panel.wide
            workspace: panel.workspace
            onFinished: {
                if (panel.wide) {
                    panel.close();
                    return;
                }
                panel.keysOver = false;
                shortcuts.forceActiveFocus();
            }
        }
    }
}
