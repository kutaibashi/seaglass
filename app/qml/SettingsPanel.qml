pragma ComponentBehavior: Bound

import QtQuick
import Seaglass

/// The settings, over everything else. Each one stands in the settings file and
/// counts as soon as it is changed.
Item {
    id: panel

    required property Workspace workspace
    required property Updates updates
    /// What of the window lies above the panel.
    property real above: 0
    /// The groups, as they stand at the side.
    readonly property var groups: [qsTr("Look"), qsTr("Text and language"), qsTr("Sessions"), "Claude", qsTr("New to terminals"), qsTr("Advanced"), qsTr("Shortcuts"), qsTr("About")]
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
    /// It is there for the person. A moment longer it can be seen while it goes.
    property bool opened: false
    /// It was open once, so its pictures are drawn.
    property bool known: false
    /// How many of the advanced features are on.
    readonly property int extrasOn: Array.from(more.children).filter(child => (child as Toggle)?.on === true).length

    signal closed
    signal claudeWanted
    signal restartAsked
    signal versionAsked
    /// A page to read beside the session.
    signal pageAsked(url file)
    /// Something would be deleted. The words are functions.
    signal asked(var what, var yes, var then)

    function open() {
        if (opened) {
            close();
            return;
        }
        choose(0);
        known = true;
        leaves.stop();
        opened = true;
        last = field;
        takeFocus();
        if (Look.moves) {
            comes.restart();
        } else {
            veil.opacity = 1;
            card.opacity = 1;
            card.scale = 1;
        }
    }
    function close() {
        if (!opened)
            return;
        opened = false;
        comes.stop();
        if (Look.moves)
            leaves.restart();
        closed();
    }
    function takeFocus() {
        (last.visible ? last : field).forceActiveFocus(Qt.TabFocusReason);
    }
    function choose(at: int) {
        const further = at > group;
        const other = at !== group || wanted !== "";
        field.text = "";
        keysOver = false;
        group = at;
        page.contentY = 0;
        // It comes from the side that the person went to.
        if (opened && other && Look.moves) {
            turn.from = further ? 10 : -10;
            turn.restart();
        }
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
        all[(at + places + all.length) % all.length].forceActiveFocus(Qt.TabFocusReason);
    }
    function change(name: string, value: var) {
        workspace.changeSetting(name, typeof value === "string" ? JSON.stringify(value) : String(value));
    }
    /// All settings, for the search. `also` is what else a person may call one.
    function entries(): var {
        const all = [];
        for (const [setting, control] of controls()) {
            const key = control.objectName;
            const entry = {key: key, text: setting.text, note: setting.note, also: key.replace(/_/g, " ").replace(/([A-Z])/g, " $1"), type: "open"};
            const several = (control as Picker) ?? (control as Cards) ?? (control as Chooser);
            if (control as Switch_) {
                entry.type = "switch";
                entry.on = (control as Switch_).on;
            } else if (several) {
                entry.type = control as Chooser ? "open" : "picker";
                entry.choices = several.choices.map(choice => ({value: choice.value, text: choice.text}));
                entry.value = several.value;
                entry.shown = several.choices.find(choice => choice.value === several.value)?.text ?? "";
            } else if (control as Stepper) {
                const stepper = control as Stepper;
                entry.type = "stepper";
                entry.value = stepper.value;
                entry.smallest = stepper.smallest;
                entry.largest = stepper.largest;
                entry.shown = String(Math.round(stepper.value * 10) / 10);
            }
            all.push(entry);
        }
        return all;
    }
    /// Every setting with what changes it.
    function controls(): var {
        const all = [];
        for (const one of Array.from(rows.children)) {
            for (const child of Array.from((one as Group)?.children ?? [])) {
                const setting = child as Setting;
                if (setting?.control)
                    all.push([setting, setting.control]);
            }
        }
        return all;
    }
    function controlOf(key: string): Item {
        return controls().map(([_, control]) => control).find(control => control.objectName === key) ?? null;
    }
    /// Turns a setting over, or gives it the next of its choices.
    function press(key: string) {
        const control = controlOf(key);
        const several = (control as Picker) ?? (control as Cards);
        // A closed page can't be pressed, but it can say so.
        if (control as Switch_)
            (control as Switch_).clicked();
        else if (several)
            several.picked(several.choices[(several.at + 1) % several.choices.length].value);
    }
    function pick(key: string, value: var) {
        const control = controlOf(key);
        ((control as Picker) ?? (control as Cards) ?? (control as Stepper))?.picked(value);
    }
    /// Opens the page where a setting stands.
    function show(key: string) {
        if (!opened)
            open();
        const control = controlOf(key);
        for (const one of Array.from(rows.children)) {
            const group = one as Group;
            if (group && Array.from(group.children).some(child => control && (child as Setting)?.control === control))
                choose(group.itemId);
        }
        // Its place is known with the next frame.
        Qt.callLater(() => {
            if (opened && control) {
                control.forceActiveFocus(Qt.TabFocusReason);
                reveal(control);
            }
        });
    }
    function reveal(item: Item) {
        last = item;
        if (item === field || item === names || item === done) {
            if (header.scrolls)
                page.contentY = 0;
        } else if (item !== keysPage) {
            const top = item.mapToItem(rows, 0, 0).y + rows.y;
            // Something of what stands around it, as far as there is room.
            const around = Math.max(0, Math.min(30, (page.height - item.height) / 2));
            page.contentY = Math.max(0, Math.min(page.contentHeight - page.height, Math.min(top - around, Math.max(page.contentY, top + item.height + around - page.height))));
        }
    }
    function revealAgain() {
        if (last.visible && last.activeFocus)
            reveal(last);
    }

    objectName: "settings"
    visible: opened || leaves.running
    enabled: opened
    onWantedChanged: page.contentY = 0
    onWideChanged: if (opened)
        Qt.callLater(takeFocus)
    Window.onActiveFocusItemChanged: {
        const stop = opened ? stops().find(stop => stop.activeFocus) : undefined;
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

    // Drawn apart from everything else, so a session that prints a lot can't hold them up.
    ParallelAnimation {
        id: comes

        OpacityAnimator {
            target: veil
            from: 0
            to: 1
            duration: 170
        }
        OpacityAnimator {
            target: card
            from: 0
            to: 1
            duration: 130
        }
        ScaleAnimator {
            target: card
            from: 0.97
            to: 1
            duration: 190
            easing.type: Easing.OutCubic
        }
    }
    // It goes quicker than it comes.
    ParallelAnimation {
        id: leaves

        OpacityAnimator {
            target: veil
            to: 0
            duration: 110
        }
        OpacityAnimator {
            target: card
            to: 0
            duration: 90
        }
        ScaleAnimator {
            target: card
            to: 0.98
            duration: 110
            easing.type: Easing.InCubic
        }
    }
    /// Another page.
    ParallelAnimation {
        id: turn

        property real from: 10

        OpacityAnimator {
            target: page
            from: 0
            to: 1
            duration: 150
        }
        OpacityAnimator {
            target: keysPage
            from: 0
            to: 1
            duration: 150
        }
        NumberAnimation {
            targets: [slide, slideKeys]
            property: "y"
            from: turn.from
            to: 0
            duration: 190
            easing.type: Easing.OutCubic
        }
    }
    // What lies behind waits, only the bar still answers.
    Veil {
        id: veil

        anchors.topMargin: -panel.above
    }
    // A press beside it closes it and does nothing else.
    MouseArea {
        anchors.fill: parent
        cursorShape: Qt.ArrowCursor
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
    /// A few words over some settings of a group.
    component Heading: Text {
        width: parent?.width ?? 0
        height: 40
        // What was looked for stands together.
        visible: panel.wanted === ""
        horizontalAlignment: Text.AlignLeft
        verticalAlignment: Text.AlignBottom
        bottomPadding: 6
        color: Look.dim
        font.pixelSize: 15
    }
    /// A setting: its picture, its word, what it does, and what changes it.
    component Setting: Item {
        id: setting

        required property string text
        property string note
        /// The keys that belong to it, before the note.
        property string keys
        property Item control
        /// See `SettingPicture`, and whether it is in colour.
        property string picture
        property bool on: true
        /// What changes it takes all of the width, below its word.
        property bool below: false
        /// A press anywhere on it is one on its control.
        property bool pressable: false
        readonly property bool fits: panel.wanted === "" || panel.workspace.fits(panel.wanted, [text, note, keys, (parent as Group)?.heading ?? ""].join(" "))
        readonly property bool pictured: picture !== "" && width >= 480
        readonly property real start: pictured ? 112 : 0
        /// Too narrow for both beside each other.
        readonly property bool stacked: below || (control && width - start - control.width < 190)

        default property alias content: place.data

        visible: fits
        width: parent?.width ?? 0
        height: Math.max(pictured ? 78 : 56, stacked ? words.height + place.height + (below ? 18 : 24) : Math.max(words.height, place.height) + 20)
        onOnChanged: if (on)
            (drawn.item as SettingPicture)?.play()

        Ground {
            anchors.fill: parent
            anchors.leftMargin: -10
            anchors.rightMargin: -10
            visible: setting.pressable
            radius: 8
            over: under.hovered
            ink: Look.button
            light: 0.4
        }
        HoverHandler {
            id: under

            cursorShape: setting.pressable ? Qt.PointingHandCursor : Qt.ArrowCursor
            onHoveredChanged: if (hovered)
                (drawn.item as SettingPicture)?.play()
        }
        MouseArea {
            anchors.fill: parent
            enabled: setting.pressable
            onClicked: {
                setting.control.forceActiveFocus(Qt.MouseFocusReason);
                (setting.control as Switch_)?.click();
            }
        }
        Loader {
            id: drawn

            anchors.left: parent.left
            anchors.verticalCenter: parent.verticalCenter
            active: panel.known && setting.pictured
            sourceComponent: SettingPicture {
                of: setting.picture
                on: setting.on
                shines: under.hovered
            }
        }
        Column {
            id: words

            anchors.left: parent.left
            anchors.leftMargin: setting.start
            y: setting.stacked ? 8 : (parent.height - height) / 2
            width: (setting.stacked ? parent.width : parent.width - place.width - 24) - setting.start
            spacing: 2

            Text {
                width: parent.width
                horizontalAlignment: Text.AlignLeft
                wrapMode: Text.Wrap
                color: setting.below ? Look.dim : Look.text
                font.pixelSize: setting.below ? 15 : 17
                font.weight: setting.below ? Font.Normal : Font.Medium
                text: setting.text
            }
            Item {
                width: parent.width
                height: Math.max(cap.visible ? cap.height : 0, told.height)
                visible: setting.note !== ""

                KeyCap {
                    id: cap

                    anchors.left: parent.left
                    keys: setting.keys
                }
                Text {
                    id: told

                    anchors.right: parent.right
                    anchors.left: cap.visible ? cap.right : parent.left
                    anchors.leftMargin: cap.visible ? 8 : 0
                    // One line stands beside the middle of the keys.
                    y: cap.visible ? Math.max(0, (cap.height - lineHeightOf.height) / 2) : 0
                    horizontalAlignment: Text.AlignLeft
                    wrapMode: Text.Wrap
                    color: Look.dim
                    font.pixelSize: 15
                    text: setting.note

                    FontMetrics {
                        id: lineHeightOf

                        font: told.font
                    }
                }
            }
        }
        Item {
            id: place

            // Below the words it stands where they begin.
            x: setting.stacked !== (Application.layoutDirection === Qt.RightToLeft) ? 0 : parent.width - width
            y: setting.stacked ? words.y + words.height + (setting.below ? 6 : 8) : (parent.height - height) / 2
            width: childrenRect.width
            height: childrenRect.height
        }
    }
    component Toggle: Setting {
        id: toggle

        required property string key

        signal turned

        control: lever
        pressable: true

        Switch_ {
            id: lever

            objectName: toggle.key
            text: toggle.text
            on: toggle.on
            onClicked: toggle.turned()
        }
    }
    /// One that is off until the person turns it on.
    component Extra: Toggle {
        on: panel.workspace.extras.includes(key)
        onTurned: panel.change(key, !on)
    }

    Rectangle {
        id: card

        objectName: "settingsCard"
        anchors.centerIn: parent
        width: Math.min(parent.width - 2 * Look.gap, 980)
        // Always the same, whatever stands in it.
        height: Math.min(parent.height - 2 * Look.gap, 660)
        radius: Look.page
        // It lies over text, which must not shine through.
        color: Look.notice
        border.color: Look.edge
        clip: header.scrolls
        opacity: 0
        Accessible.role: Accessible.Dialog
        Accessible.name: qsTr("Settings")

        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.ArrowCursor
            acceptedButtons: Qt.AllButtons
        }
        Item {
            id: side

            anchors.left: parent.left
            width: panel.wide ? 220 : 0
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
            Item {
                id: names

                /// The mouse chose, and needs no ring to be told where it is.
                property bool pressed: false

                /// The last ones are for later, and stand a little apart.
                function placeOf(index: int): real {
                    return index * 40 + (index >= 5 ? 14 : 0);
                }
                function step(places: int) {
                    pressed = false;
                    panel.choose((panel.group + places + panel.groups.length) % panel.groups.length);
                }

                objectName: "groupNames"
                x: 12
                y: 62
                width: parent.width - 24
                height: placeOf(panel.groups.length)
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

                // It glides to where the person went.
                Rectangle {
                    y: names.placeOf(panel.group)
                    width: names.width
                    height: 38
                    radius: Look.control
                    color: Look.button
                    opacity: panel.together ? 0 : 1

                    Behavior on y {
                        enabled: Look.moves && panel.opened

                        NumberAnimation {
                            duration: 170
                            easing.type: Easing.OutCubic
                        }
                    }
                    Behavior on opacity {
                        enabled: Look.moves && panel.opened

                        NumberAnimation {
                            duration: 110
                        }
                    }
                }
                Repeater {
                    model: panel.groups
                    delegate: Ground {
                        id: entry

                        required property int index
                        required property string modelData
                        readonly property int itemId: index
                        readonly property bool isCurrent: !panel.together && index === panel.group

                        objectName: "groupName"
                        y: names.placeOf(index)
                        width: names.width
                        height: 38
                        over: area.containsMouse && !isCurrent
                        ink: Look.button
                        light: 0.45
                        border.width: names.activeFocus && !names.pressed && index === panel.group ? 2 : 0
                        border.color: Look.focus
                        Accessible.role: Accessible.PageTab
                        Accessible.name: many.text === "" ? modelData : modelData + ", " + many.text
                        Accessible.selected: isCurrent
                        Accessible.onPressAction: panel.choose(index)

                        Text {
                            anchors.left: parent.left
                            anchors.right: many.left
                            anchors.leftMargin: 12
                            anchors.rightMargin: 8
                            height: parent.height
                            horizontalAlignment: Text.AlignLeft
                            verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight
                            color: entry.isCurrent ? Look.text : Look.mix(Look.dim, Look.text, entry.share / entry.light)
                            text: entry.modelData
                        }
                        // What was turned on there is not forgotten.
                        Text {
                            id: many

                            anchors.right: parent.right
                            anchors.rightMargin: 12
                            height: parent.height
                            verticalAlignment: Text.AlignVCenter
                            color: Look.dim
                            font.pixelSize: 14
                            text: entry.index === 5 && panel.extrasOn > 0 ? qsTr("On: %1").arg(panel.extrasOn) : entry.index === 7 && panel.updates.offers ? panel.updates.newest : ""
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
            transform: Translate {
                id: slide
            }

            Column {
                id: rows

                x: 24
                y: header.scrolls ? header.height : 0
                width: page.width - 48

                Group {
                    itemId: 0

                    Setting {
                        id: themeRow

                        text: qsTr("Day and night")
                        below: true
                        control: theme

                        Cards {
                            id: theme

                            objectName: "theme"
                            width: themeRow.width
                            name: themeRow.text
                            choices: [
                                {
                                    value: "system",
                                    text: qsTr("As the system"),
                                    windows: [Look.coloursOf(false, Look.tint), Look.coloursOf(true, Look.tint)]
                                },
                                {
                                    value: "day",
                                    text: qsTr("Day"),
                                    windows: [Look.coloursOf(false, Look.tint)]
                                },
                                {
                                    value: "night",
                                    text: qsTr("Night"),
                                    windows: [Look.coloursOf(true, Look.tint)]
                                }
                            ]
                            value: panel.workspace.theme === Workspace.Theme.Day ? "day" : panel.workspace.theme === Workspace.Theme.Night ? "night" : "system"
                            onPicked: value => panel.change("theme", value)
                        }
                    }
                    Setting {
                        id: tintRow

                        text: qsTr("Glass")
                        below: true
                        control: tint

                        Cards {
                            id: tint

                            objectName: "tint"
                            width: tintRow.width
                            name: tintRow.text
                            choices: [
                                {
                                    value: "smoke",
                                    text: qsTr("Smoke"),
                                    windows: [Look.coloursOf(Look.night, Workspace.Tint.Smoke)]
                                },
                                {
                                    value: "blue",
                                    text: qsTr("Blue"),
                                    windows: [Look.coloursOf(Look.night, Workspace.Tint.Blue)]
                                },
                                {
                                    value: "teal",
                                    text: qsTr("Teal"),
                                    windows: [Look.coloursOf(Look.night, Workspace.Tint.Teal)]
                                }
                            ]
                            value: choices[panel.workspace.tint].value
                            onPicked: value => {
                                Look.blend();
                                panel.change("glass", value);
                            }
                        }
                    }
                    Item {
                        width: 1
                        height: 10
                        visible: panel.wanted === ""
                    }
                    Setting {
                        text: Look.night ? qsTr("Colours at night") : qsTr("Colours by day")
                        note: Look.onWindows ? qsTr("Of sessions. Every colour stays readable.") : qsTr("Of sessions, also those from Konsole. Every colour stays readable.")
                        control: colours

                        Row {
                            spacing: 12

                            ColourStrip {
                                anchors.verticalCenter: parent.verticalCenter
                                ground: colours.choices[colours.at]?.ground ?? "transparent"
                                inks: colours.choices[colours.at]?.inks ?? []
                            }
                            Chooser {
                                id: colours

                                objectName: "colours"
                                name: Look.night ? qsTr("Colours at night") : qsTr("Colours by day")
                                // Looked up again whenever the panel opens, and in the new glass.
                                choices: panel.opened && Look.tint >= 0 ? panel.workspace.colourChoices(Look.night) : []
                                value: Look.night ? panel.workspace.nightColours : panel.workspace.dayColours
                                onPicked: value => panel.change(Look.night ? "night_colours" : "day_colours", value)
                            }
                        }
                    }
                    Toggle {
                        key: "solid"
                        picture: "solid"
                        text: qsTr("Solid panels")
                        note: qsTr("Your desktop no longer shines through")
                        on: panel.workspace.solidPanels
                        onTurned: panel.change("solid_panels", !on)
                    }
                    Setting {
                        picture: "lines" + panel.workspace.rowLines
                        text: qsTr("Lines for each session")
                        note: qsTr("In the sidebar: its name, then its last words")
                        control: rowLines

                        Picker {
                            id: rowLines

                            objectName: "rowLines"
                            name: qsTr("Lines for each session")
                            choices: [
                                {
                                    value: 1,
                                    text: qsTr("One")
                                },
                                {
                                    value: 2,
                                    text: qsTr("Two")
                                },
                                {
                                    value: 3,
                                    text: qsTr("Three")
                                }
                            ]
                            value: panel.workspace.rowLines
                            onPicked: value => panel.change("row_lines", value)
                        }
                    }
                }
                Group {
                    itemId: 1

                    // What is chosen below is seen here at once.
                    Rectangle {
                        objectName: "textSample"
                        width: parent.width
                        // The buttons below stay where they are, whatever the size.
                        height: 112
                        visible: panel.wanted === ""
                        radius: 8
                        color: Look.session
                        border.color: Look.edge
                        clip: true

                        Column {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 18
                            anchors.verticalCenter: parent.verticalCenter

                            component Sample: Text {
                                /// What a session could say. Nobody translates it.
                                required property string says
                                property bool arabic: false
                                // Arabic letters are drawn a little larger there.
                                property real points: panel.workspace.textSize * (arabic ? 1.12 : 1)

                                width: parent.width
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: says
                                color: Look.text
                                lineHeightMode: Text.FixedHeight
                                lineHeight: Math.round(fontInfo.pixelSize / (arabic ? 1.12 : 1) * panel.workspace.lineSpace)
                                verticalAlignment: Text.AlignVCenter
                                font: {
                                    // Another one changes it, too.
                                    panel.workspace.latinFont;
                                    panel.workspace.naskh;
                                    return panel.workspace.sessionFont(points, arabic);
                                }

                                Behavior on points {
                                    enabled: Look.moves

                                    NumberAnimation {
                                        duration: 150
                                        easing.type: Easing.OutCubic
                                    }
                                }
                                Behavior on lineHeight {
                                    enabled: Look.moves

                                    NumberAnimation {
                                        duration: 150
                                        easing.type: Easing.OutCubic
                                    }
                                }
                            }
                            Sample {
                                LayoutMirroring.enabled: false
                                horizontalAlignment: Text.AlignLeft
                                says: "$ npm run build"
                            }
                            Sample {
                                LayoutMirroring.enabled: false
                                horizontalAlignment: Text.AlignRight
                                arabic: true
                                says: "أصلحت الملفين، ونجحت الاختبارات كلها."
                            }
                        }
                    }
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
                    Setting {
                        text: qsTr("Latin letters")
                        note: qsTr("In sessions. Only fonts whose letters are all equally wide")
                        control: latin

                        Chooser {
                            id: latin

                            objectName: "latin"
                            name: qsTr("Latin letters")
                            choices: panel.opened ? panel.workspace.latinFonts().map(font => ({
                                        value: font,
                                        text: font,
                                        family: font
                                    })) : []
                            value: panel.workspace.latinFont
                            onPicked: value => panel.change("latin_font", value)
                        }
                    }
                    Setting {
                        id: lettersRow

                        text: qsTr("Arabic letters")
                        below: true
                        control: letters

                        Cards {
                            id: letters

                            objectName: "letters"
                            width: lettersRow.width
                            name: lettersRow.text
                            choices: [
                                {
                                    value: "plex",
                                    text: qsTr("Modern"),
                                    family: "IBM Plex Sans Arabic",
                                    sample: "الملف جاهز"
                                },
                                {
                                    value: "naskh",
                                    text: qsTr("Naskh"),
                                    family: "Noto Naskh Arabic",
                                    sample: "الملف جاهز"
                                }
                            ]
                            value: panel.workspace.naskh ? "naskh" : "plex"
                            onPicked: value => panel.change("arabic_font", value)
                        }
                    }
                    Item {
                        width: 1
                        height: 10
                        visible: panel.wanted === ""
                    }
                    Toggle {
                        key: "arrows"
                        picture: "arrows"
                        text: qsTr("Arrow keys follow the text")
                        note: qsTr("Left always goes left, also in Arabic")
                        on: panel.workspace.arrowsFollowText
                        onTurned: panel.change("arrows_follow_text", !on)
                    }
                    Heading {
                        text: qsTr("Speaking")
                    }
                    Extra {
                        id: voice

                        key: "voice"
                        picture: "voice"
                        text: qsTr("Type by speaking")
                        keys: panel.workspace.keysOf(Workspace.Act.Speak)
                        note: qsTr("Hold the keys while you speak, or press them once and once more. Nothing you say leaves this computer.")
                    }
                    Setting {
                        text: qsTr("What you speak")
                        note: qsTr("Arabic is best as it is written, not in dialect")
                        control: speech
                        visible: fits && (voice.on || panel.wanted !== "")

                        Picker {
                            id: speech

                            objectName: "voiceLanguage"
                            name: qsTr("What you speak")
                            choices: [
                                {
                                    value: "both",
                                    text: qsTr("Both")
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
                            value: panel.workspace.voiceLanguage
                            onPicked: value => panel.change("voice_language", value)
                        }
                    }
                    Setting {
                        id: spokenRow

                        text: qsTr("Words it should know, with commas between them. \"heard = written\" corrects one.")
                        below: true
                        control: spoken
                        visible: fits && (voice.on || panel.wanted !== "")

                        Rectangle {
                            width: spokenRow.width
                            height: 38
                            radius: Look.control
                            color: Look.button
                            border.width: spoken.activeFocus ? 2 : 1
                            border.color: spoken.activeFocus ? Look.focus : Look.edge

                            TextInput {
                                id: spoken

                                function keep() {
                                    if (text !== panel.workspace.voiceWords)
                                        panel.change("voice_words", text);
                                }

                                objectName: "voiceWords"
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                verticalAlignment: TextInput.AlignVCenter
                                clip: true
                                selectByMouse: true
                                maximumLength: 1000
                                color: Look.text
                                selectionColor: Look.focus
                                selectedTextColor: Look.inkOnFocus
                                text: panel.workspace.voiceWords
                                Accessible.name: spokenRow.text
                                onEditingFinished: keep()
                                onActiveFocusChanged: if (!activeFocus)
                                    keep()
                            }
                            Text {
                                anchors.fill: spoken
                                visible: spoken.text === "" && spoken.preeditText === ""
                                horizontalAlignment: Text.AlignLeft
                                verticalAlignment: Text.AlignVCenter
                                elide: Text.ElideRight
                                color: Look.dim
                                text: qsTr("Seaglass, red me = README")
                            }
                        }
                    }
                }
                Group {
                    itemId: 2

                    Toggle {
                        key: "alerts"
                        picture: "alerts"
                        text: qsTr("Tell me when a session needs me")
                        note: qsTr("A message on the desktop, also when one is done")
                        on: panel.workspace.alerts
                        onTurned: panel.change("alerts", !on)
                    }
                    Toggle {
                        key: "remind"
                        picture: "remind"
                        visible: panel.workspace.alerts
                        text: qsTr("Remind me of a question")
                        note: qsTr("Once more, when nobody has looked at it for three minutes")
                        on: panel.workspace.remind
                        onTurned: panel.change("remind", !on)
                    }
                    Extra {
                        key: "alert_sound"
                        picture: "sound"
                        visible: panel.workspace.alerts
                        text: qsTr("A sound with the message")
                        note: qsTr("The one your desktop has for new messages")
                    }
                    Toggle {
                        key: "keepRunning"
                        picture: "keepRunning"
                        text: qsTr("Go on when the window closes")
                        note: qsTr("What runs is there again when you open it")
                        on: panel.workspace.keepRunning
                        onTurned: panel.change("keep_running", !on)
                    }
                    Toggle {
                        key: "output"
                        picture: "output"
                        text: qsTr("Keep old output for 14 days")
                        note: qsTr("It is there again after a restart")
                        on: panel.workspace.keepOutput
                        onTurned: {
                            if (on)
                                panel.asked(() => qsTr("The output of all sessions that was kept is deleted. What is on the screen stays."), () => qsTr("Delete and stop keeping"), () => panel.change("keep_output", false));
                            else
                                panel.change("keep_output", true);
                        }
                    }
                    Heading {
                        text: qsTr("Memory")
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
                            onClicked: panel.asked(() => qsTr("The search forgets all commands. Conversations stay, because the AIs keep them themselves."), () => qsTr("Forget the commands"), () => panel.workspace.clearSearch())
                        }
                    }
                }
                Group {
                    itemId: 3

                    Toggle {
                        key: "awaySwitch"
                        picture: "away"
                        text: qsTr("Say what happened while I was away")
                        note: qsTr("On top of the session, when you come back after a minute or more")
                        on: panel.workspace.tellAway
                        onTurned: panel.change("tell_away", !on)
                    }
                    Toggle {
                        key: "limitsSwitch"
                        picture: "limits"
                        text: qsTr("Show how much of the limits is used")
                        note: qsTr("Below your projects, and when a conversation is nearly full")
                        on: panel.workspace.claudeLimits
                        onTurned: panel.change("claude_limits", !on)
                    }
                    Toggle {
                        key: "callsSwitch"
                        picture: "calls"
                        text: qsTr("Show which AIs are called")
                        note: qsTr("When Claude asks Codex something, for example, its mark stands at that conversation. A press shows what was said.")
                        on: panel.workspace.followsCalls
                        onTurned: panel.change("calls", !on)
                    }
                    Extra {
                        key: "press_answers"
                        picture: "answers"
                        text: qsTr("Answer questions with the mouse")
                        note: qsTr("Press an answer of Claude, Codex or Antigravity instead of typing its number")
                    }
                    Toggle {
                        key: "clean_copy"
                        picture: "clean"
                        text: qsTr("Copy whole paragraphs from Claude")
                        note: qsTr("Without the margin and the broken lines. Tables go into a spreadsheet. With Alt held, you copy exactly what you see.")
                        on: panel.workspace.cleanCopy
                        onTurned: panel.change("clean_copy", !on)
                    }
                    Toggle {
                        key: "awake"
                        picture: "awake"
                        text: qsTr("Stay awake while an AI works")
                        note: qsTr("The computer does not go to sleep by itself during a reply")
                        on: panel.workspace.stayAwake
                        onTurned: panel.change("stay_awake", !on)
                    }
                }
                Group {
                    itemId: 4

                    Extra {
                        key: "guide"
                        picture: "guide"
                        text: qsTr("Explain what is going on")
                        note: qsTr("A line at the foot explains commands and errors, until you know them")
                    }
                    Toggle {
                        key: "shorter_ways"
                        picture: "shorter"
                        text: qsTr("Tell me of shorter ways")
                        note: qsTr("One line, once, after you did something the long way several times")
                        on: panel.workspace.shorterWays
                        onTurned: panel.change("shorter_ways", !on)
                    }
                    Extra {
                        key: "careful"
                        picture: "careful"
                        text: qsTr("Ask before what can't be undone")
                        note: qsTr("Deleting for good waits until you say yes. It knows many such commands, but not all.")
                    }
                    Extra {
                        key: "easy_copy"
                        picture: "copy"
                        text: qsTr("Copy and paste as everywhere")
                        keys: "Ctrl+C"
                        note: qsTr("Copies what is selected. With nothing selected, it stops the program")
                    }
                    Extra {
                        key: "tasks"
                        picture: "tasks"
                        text: qsTr("Find commands in my own words")
                        note: qsTr("Such as \"unpack a zip file\" in the search. The command is put at the prompt, and never run.")
                    }
                    Heading {
                        text: qsTr("Learn")
                    }
                    Setting {
                        text: qsTr("Practice")
                        note: qsTr("Ten small lessons with made-up files, in a folder of their own")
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
                    id: more

                    itemId: 5

                    Heading {
                        text: qsTr("Reading output")
                    }
                    Extra {
                        key: "easy_width"
                        picture: "easyWidth"
                        text: qsTr("Lines that are easy to read")
                        note: qsTr("On a wide screen, the text keeps to about 100 letters a line, in the middle")
                    }
                    Extra {
                        key: "command_on_top"
                        picture: "onTop"
                        text: qsTr("Keep the command above its output")
                        note: qsTr("Press it to go up to where it was typed")
                    }
                    Extra {
                        key: "fold_output"
                        picture: "fold"
                        text: qsTr("Fold the output of each command")
                        keys: panel.workspace.keysOf(Workspace.Act.Fold)
                        note: qsTr("Lists the commands, and finds lines in them")
                    }
                    Extra {
                        key: "copy_on_select"
                        picture: "select"
                        text: qsTr("Copy as soon as I select")
                        note: qsTr("It replaces what was copied before")
                    }
                    Extra {
                        key: "hints"
                        picture: "hints"
                        text: qsTr("Letters on paths and links")
                        keys: panel.workspace.keysOf(Workspace.Act.Hints)
                        note: qsTr("Shows them. A letter copies, and with Shift it opens")
                    }
                    Heading {
                        text: qsTr("Typing")
                    }
                    Extra {
                        key: "command_box"
                        picture: "commandBox"
                        text: qsTr("Write commands in a box")
                        note: qsTr("It suggests what you ran before, and the files there")
                    }
                    Extra {
                        key: "fixes"
                        picture: "fixes"
                        text: qsTr("Help after common mistakes")
                        keys: "Tab"
                        note: qsTr("Takes the suggestion. Fixed rules, without AI, and nothing runs by itself")
                    }
                    Heading {
                        text: qsTr("Windows and sidebar")
                    }
                    Extra {
                        key: "servers"
                        picture: "servers"
                        text: qsTr("My servers in the search")
                        note: qsTr("Those in ~/.ssh/config. The command is put at the prompt, and a session on a server has a sign.")
                    }
                    Extra {
                        key: "more_windows"
                        picture: "windows"
                        text: qsTr("Sessions in their own windows")
                        note: qsTr("From the menu of a session in the sidebar")
                    }
                    Extra {
                        key: "drop_down"
                        picture: "drop"
                        text: qsTr("Bring a session down with one key")
                        keys: Look.onWindows ? "Windows+F12" : ""
                        note: Look.onWindows ? qsTr("From the top of the screen, while the program runs") : qsTr("From the top of the screen, while the program runs. The desktop asks you for the key.")
                    }
                    Extra {
                        key: "tray"
                        picture: "tray"
                        text: qsTr("A sign beside the clock")
                        note: qsTr("It says who waits for you, and a click leads there")
                    }
                    Heading {
                        text: qsTr("AI")
                    }
                    Extra {
                        key: "sessions_from_inside"
                        picture: "fromInside"
                        text: qsTr("Let Claude open sessions")
                        note: qsTr("It can also show you a page or tell you something")
                    }
                    Extra {
                        key: "ai"
                        picture: "helper"
                        text: qsTr("A helper with AI")
                        note: qsTr("Explains output and finds commands, with your own key or a model on this computer. You see what is sent, and it never runs anything.")
                    }
                    Heading {
                        text: qsTr("All settings together")
                    }
                    Setting {
                        text: qsTr("Settings file")
                        note: qsTr("Everything here also stands there")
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
                    Setting {
                        text: qsTr("Save a copy")
                        note: qsTr("For another computer, or to come back to")
                        control: saves

                        Choice {
                            id: saves

                            objectName: "saveSettings"
                            activeFocusOnTab: false
                            text: qsTr("Save…")
                            Accessible.name: qsTr("Save a copy of the settings")
                            onClicked: copies.save()
                        }
                    }
                    Setting {
                        text: qsTr("Bring a copy back")
                        note: qsTr("It replaces all settings and shortcuts")
                        control: bringsBack

                        Choice {
                            id: bringsBack

                            objectName: "bringSettingsBack"
                            activeFocusOnTab: false
                            text: qsTr("Choose…")
                            Accessible.name: qsTr("Choose a copy of the settings")
                            onClicked: copies.bringBack()
                        }
                    }
                    Setting {
                        text: qsTr("As on the first day")
                        note: qsTr("All settings and shortcuts. Projects and sessions stay.")
                        control: resets

                        Choice {
                            id: resets

                            objectName: "resetSettings"
                            activeFocusOnTab: false
                            text: qsTr("Reset…")
                            Accessible.name: qsTr("Reset all settings")
                            onClicked: copies.reset()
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
                Group {
                    itemId: 7

                    Item {
                        objectName: "who"
                        width: parent.width
                        height: 104
                        visible: panel.wanted === ""

                        Image {
                            id: logo

                            anchors.left: parent.left
                            y: 10
                            width: 72
                            height: 72
                            sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
                            source: "qrc:/about/seaglass-256.png"
                            Accessible.ignored: true
                        }
                        Column {
                            anchors.left: logo.right
                            anchors.leftMargin: 18
                            anchors.right: parent.right
                            anchors.verticalCenter: logo.verticalCenter
                            spacing: 2

                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignLeft
                                color: Look.text
                                font.pixelSize: 21
                                font.weight: Font.DemiBold
                                text: ["Seaglass", panel.updates.version].join(" ")
                            }
                            Text {
                                width: parent.width
                                horizontalAlignment: Text.AlignLeft
                                wrapMode: Text.Wrap
                                color: Look.dim
                                font.pixelSize: 15
                                text: qsTr("Made by %1").arg(qsTr("Kutaiba Shikhani"))
                            }
                        }
                    }
                    Setting {
                        id: standing

                        readonly property bool restarts: panel.updates.replaced
                        readonly property bool newer: panel.updates.newest !== ""

                        text: {
                            if (restarts)
                                return qsTr("Another version was installed");
                            if (newer)
                                return qsTr("Seaglass %1 is out").arg(panel.updates.newest);
                            return isNaN(panel.updates.asked.getTime()) ? qsTr("New versions") : qsTr("This is the newest version");
                        }
                        note: {
                            if (panel.updates.problem !== "")
                                return panel.updates.problem;
                            if (restarts)
                                return qsTr("It opens with a restart.") + (panel.workspace.keepRunning ? " " + qsTr("Your sessions go on.") : "");
                            if (newer)
                                return panel.updates.command() !== "" ? qsTr("The command that installs it is put at the prompt. Enter runs it.") : qsTr("Opens its page on GitHub");
                            return isNaN(panel.updates.asked.getTime()) ? qsTr("Not asked yet") : qsTr("Asked: %1").arg(panel.updates.asked.toLocaleString(Qt.locale(), Locale.ShortFormat));
                        }
                        control: version

                        Choice {
                            id: version

                            objectName: "checkVersion"
                            activeFocusOnTab: false
                            strong: standing.restarts || standing.newer
                            text: panel.updates.asking ? qsTr("Asking…") : standing.restarts ? qsTr("Restart") : standing.newer ? qsTr("Get it") : qsTr("Check now")
                            onClicked: {
                                if (panel.updates.replaced)
                                    panel.restartAsked();
                                else if (panel.updates.newest !== "")
                                    panel.versionAsked();
                                else
                                    panel.updates.ask();
                            }
                        }
                    }
                    Toggle {
                        key: "check_updates"
                        text: qsTr("Look for new versions once a day")
                        note: qsTr("Asks GitHub, and sends nothing about you or your sessions. Nothing is installed by itself.")
                        on: panel.workspace.checkUpdates
                        onTurned: panel.change("check_updates", !on)
                    }
                    Setting {
                        text: qsTr("What's new")
                        note: qsTr("What changed in each version")
                        control: changes

                        Choice {
                            id: changes

                            objectName: "showChanges"
                            activeFocusOnTab: false
                            text: qsTr("Read")
                            Accessible.name: qsTr("Read what changed in each version")
                            onClicked: panel.pageAsked(panel.updates.newest !== "" ? panel.updates.news() : panel.updates.changes())
                        }
                    }
                    Heading {
                        text: qsTr("Help")
                    }
                    Setting {
                        text: qsTr("Guide")
                        note: qsTr("How to use Seaglass, beside the session")
                        control: guide

                        Choice {
                            id: guide

                            objectName: "showGuide"
                            activeFocusOnTab: false
                            text: qsTr("Read")
                            Accessible.name: qsTr("Read the guide")
                            onClicked: panel.pageAsked(panel.updates.guide())
                        }
                    }
                    Setting {
                        text: qsTr("Report a problem")
                        note: qsTr("A form on GitHub, with the version and your system filled in. You see all of it before you send it.")
                        control: report

                        Choice {
                            id: report

                            objectName: "reportProblem"
                            activeFocusOnTab: false
                            text: qsTr("Open")
                            Accessible.name: qsTr("Open the form for a problem")
                            onClicked: Qt.openUrlExternally(panel.updates.form())
                        }
                    }
                    Heading {
                        text: qsTr("The program")
                    }
                    Setting {
                        text: qsTr("Source code")
                        note: "github.com/kutaibashi/seaglass"
                        control: source

                        Choice {
                            id: source

                            objectName: "openSource"
                            activeFocusOnTab: false
                            text: qsTr("Open")
                            Accessible.name: qsTr("Open the source code on GitHub")
                            onClicked: Qt.openUrlExternally("https://github.com/kutaibashi/seaglass")
                        }
                    }
                    Setting {
                        text: qsTr("License")
                        note: qsTr("Apache 2.0 with the Commons Clause: use it, change it and share it, but don't sell it")
                        control: license

                        Choice {
                            id: license

                            objectName: "openLicense"
                            activeFocusOnTab: false
                            text: qsTr("Read")
                            Accessible.name: qsTr("Read the license")
                            onClicked: Qt.openUrlExternally("https://github.com/kutaibashi/seaglass/blob/main/LICENSE")
                        }
                    }
                    Setting {
                        visible: fits && panel.updates.hasNotices
                        text: qsTr("Work of others")
                        note: qsTr("The libraries and fonts inside, and their licenses")
                        control: others

                        Choice {
                            id: others

                            objectName: "openNotices"
                            activeFocusOnTab: false
                            text: qsTr("Read")
                            Accessible.name: qsTr("Read the licenses of others")
                            onClicked: panel.updates.openNotices()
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
        SettingsFiles {
            id: copies

            workspace: panel.workspace
            onAsked: (what, yes, then) => panel.asked(what, yes, then)
            onTold: (words, undoes) => done_.say(words, 7000, undoes ? qsTr("Undo") : "")
        }
        Toast {
            id: done_

            objectName: "settingsToast"
            z: 2
            anchors.bottom: parent.bottom
            anchors.bottomMargin: 20 + note.room
            x: side.width + (parent.width - side.width - width) / 2
            onActed: copies.undo()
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
            transform: Translate {
                id: slideKeys
            }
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
