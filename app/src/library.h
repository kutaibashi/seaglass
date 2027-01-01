#pragma once

#include <QAbstractListModel>
#include <QColor>
#include <QHash>
#include <QSocketNotifier>
#include <QVariantList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

#include <array>
#include <memory>
#include <optional>
#include <vector>

#include "bridge/src/lib.rs.h"
#include "workspace.h"

/// What the search finds: sessions and projects, actions, settings, what was saved,
/// conversations with AIs, commands of earlier, and files of the project.
class Library : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    // Its groups and its kinds have some names in common.
    Q_CLASSINFO("RegisterEnumClassesUnscoped", "false")
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged REQUIRED)
    /// Whether somebody looks at it. It is empty and quiet while nobody does.
    Q_PROPERTY(bool open READ isOpen WRITE setOpen NOTIFY openChanged)
    /// Finds what one begins with: conversations and projects.
    Q_PROPERTY(bool begins MEMBER m_begins NOTIFY beginsChanged)
    /// What is looked through, and what each kind is called with how much of it fits.
    Q_PROPERTY(Library::Kind kind READ kind WRITE setKind NOTIFY kindChanged)
    Q_PROPERTY(QVariantList kinds READ kinds NOTIFY foundChanged)
    /// The settings as their page knows them: `key`, `text`, `note`, `also`, `type`,
    /// `on`, `shown`, `choices` and `value`.
    Q_PROPERTY(QVariantList settings MEMBER m_settings WRITE setSettings NOTIFY settingsChanged)
    Q_PROPERTY(QString wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    /// The row that Enter takes, or -1.
    Q_PROPERTY(int current READ current WRITE setCurrent NOTIFY currentChanged)
    /// What is known of the current row: `kind`, `title`, `isCode`, `place`, `colour`,
    /// `state`, `when`, `say`, `line`, `text`, `facts` and `deeds`, and by what its
    /// conversation is found.
    Q_PROPERTY(QVariantMap preview READ preview NOTIFY previewChanged)
    Q_PROPERTY(int count READ count NOTIFY foundChanged)
    /// The answer to what was typed is there.
    Q_PROPERTY(bool answered READ isAnswered NOTIFY foundChanged)
    /// Older conversations are still being read.
    Q_PROPERTY(bool learning READ isLearning NOTIFY foundChanged)
    /// The colour of what fits.
    Q_PROPERTY(QColor accent MEMBER m_accent NOTIFY accentChanged)

public:
    /// Every act that keys can do: `act`, `text` and `keys`.
    Q_INVOKABLE QVariantList shortcuts() const;
    /// Those from conversations on are found by another thread, a moment later.
    enum class Group { Tasks, Places, Actions, Settings, Saved, Talks, Commands, Files, Start, Servers };
    Q_ENUM(Group)
    enum class Kind { All, Sessions, Actions, Settings, Talks, Commands, Files };
    Q_ENUM(Kind)
    /// What can be done with the current row, each by its own key.
    enum class Deed { Take, Other, Keep, Forget };
    Q_ENUM(Deed)

    explicit Library(QObject *parent = nullptr);

    bool isOpen() const { return m_open; }
    void setOpen(bool open);
    Kind kind() const { return m_kind; }
    void setKind(Kind kind);
    QVariantList kinds() const;
    void setSettings(const QVariantList &settings);
    QString wanted() const { return m_wanted; }
    void setWanted(const QString &wanted);
    int current() const { return m_current; }
    void setCurrent(int row);
    QVariantMap preview() const;
    int count() const { return static_cast<int>(m_rows.size()); }
    bool isAnswered() const { return m_answered == m_wanted || !m_wake; }
    bool isLearning() const { return m_learning; }

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    /// Goes one row or a page on. A row more than the last is the first.
    Q_INVOKABLE void step(int rows);
    /// Goes to the next kind, or to the one before.
    Q_INVOKABLE void turn(int kinds);
    /// Takes the current row, once the answer to what was typed is there. `other` is
    /// the second thing that can be done with it, such as only reading it.
    Q_INVOKABLE void take(bool other = false);
    /// Deletes the current row, if it was saved. Returns whether it was.
    Q_INVOKABLE bool forget();
    /// Asks to save the current row, if it is a command. Returns whether it is.
    Q_INVOKABLE bool keep();
    /// Does one of the `deeds`.
    Q_INVOKABLE void act(Library::Deed deed);

Q_SIGNALS:
    void workspaceChanged();
    void openChanged();
    void kindChanged();
    void settingsChanged();
    void previewChanged();
    void beginsChanged();
    void wantedChanged();
    void currentChanged();
    void foundChanged();
    void accentChanged();
    /// The search is through with its work.
    void done();
    /// An action was chosen, for the window to do.
    void asked(Workspace::Act act);
    /// A saved command has blanks to fill in.
    void blanksAsked(const QString &command);
    /// A saved message was chosen.
    void messageAsked(const QString &text);
    /// The person wants to save a command.
    void keepingAsked(const QString &command);
    /// A conversation was chosen to be read. The session is 0 when none holds it.
    void readingAsked(int session, const Talk &talk);
    /// A setting is to be changed, or to be shown among the others.
    void settingPressed(const QString &key);
    void settingAsked(const QString &key);
    /// Claude is to begin with these words.
    void startAsked(const QString &words);

private:
    struct Row
    {
        Group group = Group::Places;
        /// What stands above it, unless that stands above the row before.
        QString heading;
        /// What it is, to know it again.
        QString key;
        QString title;
        QString line;
        /// How it stands or what it is, where, and when.
        QString note;
        QString place;
        QString when;
        QString keys;
        /// As in `core::StateKind`, or -1.
        int state = -1;
        /// The AI in a session or of a conversation.
        QString assistant;
        /// A server, or a session on one.
        bool onServer = false;
        bool isCode = false;
        bool failed = false;
        /// Of a conversation: another AI or a command asked there, not the person.
        bool isCall = false;
        /// Of a session, a project or an act. Of a conversation, the session
        /// that holds it.
        int id = 0;
        /// Of a conversation, where its program keeps it. Of something saved, its text.
        QString account;
        /// Of a conversation or a project.
        QString folder;
        /// Of a command, how it ended: its code, or -1, and how many seconds it took.
        int code = -1;
        int took = 0;

        Talk talk() const { return {assistant, account, key, folder}; }

        bool operator==(const Row &) const = default;
    };
    using Rows = std::vector<Row>;

    void search();
    void takeFound();
    /// Puts the rows together again.
    void gather();
    /// What is there before anything is typed: who needs the person, where they were,
    /// and what the session before them offers.
    Rows first() const;
    /// What fits, of all kinds or of one.
    Rows fitting();
    Rows sessions() const;
    Rows projects() const;
    Rows actions() const;
    Row actionRow(Workspace::Act act, const QString &title) const;
    Rows changeable() const;
    Rows saved() const;
    /// What a beginner may want to do, in plain words.
    Rows tasks() const;
    Rows servers() const;
    /// Conversations, without those whose session is listed.
    Rows talks(const Rows &places) const;
    Rows files() const;
    /// What is chosen often goes up among those that fit alike.
    template <typename Alike>
    void prefer(Rows &rows, Alike alike) const;
    double weightOf(const Row &row) const;
    static QString plain(const QString &text, bool isCode = false);
    static QString headingOf(Group group);
    const Row *now() const;
    bool isOf(Group group) const { return now() && now()->group == group; }
    /// Whether the session with the keyboard holds Claude.
    bool isWithClaude() const;
    /// An AI is there whose conversations can be read.
    bool isInTalk() const;
    int colourOf(const QString &folder) const;
    QVariantMap settingOf(const QString &key) const;
    /// Tells that this was chosen.
    void note(const Row &row);
    void choose(const Row &row, bool other);
    /// Marked words, safe to show whatever they are.
    QString marked(const rust::Vec<core::Span> &spans, bool isCode) const;

    Workspace *m_workspace = nullptr;
    bool m_open = false;
    bool m_begins = false;
    Kind m_kind = Kind::All;
    QVariantList m_settings;
    QString m_wanted;
    int m_current = -1;
    /// The person moved to the current row, so it stays while more is found.
    bool m_moved = false;
    /// Enter was pressed before the answer came.
    bool m_hurried = false;
    /// It was pressed for the second thing.
    bool m_other = false;
    bool m_learning = false;
    /// The text that the last answer was for. Nothing before the first one.
    std::optional<QString> m_answered;
    Rows m_talks;
    Rows m_commands;
    Rows m_files;
    /// How many of each there are in all.
    std::array<int, 7> m_counts{};
    int m_talksMany = 0;
    int m_commandsMany = 0;
    int m_filesMany = 0;
    /// What was chosen often, and how much that counts.
    QHash<QString, double> m_often;
    Rows m_rows;
    QColor m_accent;
    std::unique_ptr<QSocketNotifier> m_wake;
};
