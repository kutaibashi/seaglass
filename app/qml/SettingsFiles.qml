import QtQuick
import QtQuick.Dialogs
import Seaglass

/// Saves a copy of the settings, brings one back, or makes them as on the first day.
Item {
    id: files

    required property Workspace workspace
    /// What the settings were before, to go back to.
    property string before

    /// Something would be deleted. The words are functions.
    signal asked(var what, var yes, var then)
    /// What was done. The last one can be undone.
    signal told(string words, bool undoes)

    function save() {
        saver.open();
    }
    function bringBack() {
        finder.open();
    }
    function reset() {
        const usual = workspace.usualSettings();
        const forgets = workspace.weighSettings(usual) === Workspace.Weight.Forgets;
        asked(() => qsTr("All settings and shortcuts become what they were on the first day. Projects, sessions and saved commands stay.") + (forgets ? "\n" + lost() : ""), () => qsTr("Reset"), () => replace(usual, qsTr("The settings are as on the first day.")));
    }
    function undo() {
        workspace.replaceSettings(before);
    }
    function lost(): string {
        return qsTr("The output of all sessions that was kept is deleted. What is on the screen stays.");
    }
    function replace(text: string, words: string) {
        before = workspace.settingsText();
        if (workspace.replaceSettings(text))
            told(words, true);
    }
    function take(file: url) {
        const text = workspace.textOfFile(file);
        const done = () => replace(text, qsTr("The settings are those of the file."));
        switch (workspace.weighSettings(text)) {
        case Workspace.Weight.Wrong:
            told(qsTr("This is no settings file of Seaglass. Nothing was changed."), false);
            break;
        case Workspace.Weight.Forgets:
            asked(() => lost(), () => qsTr("Delete and take over"), done);
            break;
        default:
            done();
        }
    }
    function keep(file: url) {
        told(workspace.saveSettings(file) ? qsTr("The settings are saved.") : qsTr("The settings could not be saved there."), false);
    }

    FolderChooser {
        id: saver

        title: qsTr("Save a copy of the settings")
        suggested: "seaglass-settings.toml"
        onChosen: file => files.keep(file)
        // Without the desktop's own window, Qt's does.
        onUnavailable: {
            plainSaver.active = true;
            (plainSaver.item as FileDialog).open();
        }
    }
    FolderChooser {
        id: finder

        title: qsTr("Choose a copy of the settings")
        filter: qsTr("Settings")
        endings: ["toml"]
        onChosen: file => files.take(file)
        onUnavailable: {
            plainFinder.active = true;
            (plainFinder.item as FileDialog).open();
        }
    }
    Loader {
        id: plainSaver

        active: false
        sourceComponent: FileDialog {
            title: saver.title
            fileMode: FileDialog.SaveFile
            onAccepted: files.keep(selectedFile)
        }
    }
    Loader {
        id: plainFinder

        active: false
        sourceComponent: FileDialog {
            title: finder.title
            nameFilters: [finder.filter + " (*.toml)"]
            onAccepted: files.take(selectedFile)
        }
    }
}
