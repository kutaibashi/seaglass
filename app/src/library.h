#pragma once

#include <QAbstractListModel>
#include <QColor>
#include <QSocketNotifier>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <vector>

#include "bridge/src/lib.rs.h"
#include "workspace.h"

/// What the palette finds: sessions and projects, actions, conversations of
/// Claude Code, and commands of earlier.
class Library : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged REQUIRED)
    /// Whether somebody looks at it. It is empty and quiet while nobody does.
    Q_PROPERTY(bool open READ isOpen WRITE setOpen NOTIFY openChanged)
    /// Finds only places to go to.
    /// Finds what one begins with: conversations and projects.
    Q_PROPERTY(bool begins MEMBER m_begins NOTIFY beginsChanged)
    Q_PROPERTY(bool placesOnly READ placesOnly WRITE setPlacesOnly NOTIFY placesOnlyChanged)
    /// Finds only conversations, and more of them.
    Q_PROPERTY(bool talksOnly READ talksOnly WRITE setTalksOnly NOTIFY talksOnlyChanged)
    Q_PROPERTY(QString wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    /// The row that Enter takes, or -1.
    Q_PROPERTY(int current READ current WRITE setCurrent NOTIFY currentChanged)
    /// The current row can be read.
    Q_PROPERTY(bool currentReads READ currentReads NOTIFY currentChanged)
    /// It was saved and can be deleted, or it can be saved.
    Q_PROPERTY(bool currentIsSaved READ currentIsSaved NOTIFY currentChanged)
    Q_PROPERTY(bool currentKeeps READ currentKeeps NOTIFY currentChanged)
    Q_PROPERTY(int count READ count NOTIFY foundChanged)
    /// Older conversations are still being read.
    Q_PROPERTY(bool learning READ isLearning NOTIFY foundChanged)
    /// The colour of what fits.
    Q_PROPERTY(QColor accent MEMBER m_accent NOTIFY accentChanged)

public:
    /// Every act that keys can do: `act`, `text` and `keys`.
    Q_INVOKABLE QVariantList shortcuts() const;
    enum class Group { Tasks, Places, Actions, Saved, Talks, Commands };
    Q_ENUM(Group)

    explicit Library(QObject *parent = nullptr);

    bool isOpen() const { return m_open; }
    void setOpen(bool open);
    bool placesOnly() const { return m_placesOnly; }
    void setPlacesOnly(bool only);
    bool talksOnly() const { return m_talksOnly; }
    void setTalksOnly(bool only);
    QString wanted() const { return m_wanted; }
    void setWanted(const QString &wanted);
    int current() const { return m_current; }
    void setCurrent(int row);
    bool currentReads() const;
    bool currentIsSaved() const { return isOf(Group::Saved); }
    bool currentKeeps() const { return isOf(Group::Commands); }
    int count() const { return static_cast<int>(m_rows.size()); }
    bool isLearning() const { return m_learning && !m_placesOnly; }

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    /// Goes one row or a page on. A row more than the last is the first.
    Q_INVOKABLE void step(int rows);
    /// Takes the current row, once the answer to what was typed is there. A
    /// conversation can be read instead of going on with it.
    Q_INVOKABLE void take(bool reads = false);
    /// Deletes the current row, if it was saved.
    Q_INVOKABLE void forget();
    /// Asks to save the current row, if it is a command.
    Q_INVOKABLE void keep();

Q_SIGNALS:
    void workspaceChanged();
    void openChanged();
    void placesOnlyChanged();
    void talksOnlyChanged();
    void beginsChanged();
    void wantedChanged();
    void currentChanged();
    void foundChanged();
    void accentChanged();
    /// The palette is through with its work.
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
    void readingAsked(int session, const QString &account, const QString &conversation, const QString &folder);

private:
    struct Row
    {
        Group group = Group::Places;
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
        /// The AI in a session.
        QString assistant;
        bool isCode = false;
        /// Of a session, a project or an act. Of a conversation, the session
        /// that holds it.
        int id = 0;
        /// Of something saved, its text.
        QString account;
        /// Of a conversation or a project.
        QString folder;

        bool operator==(const Row &) const = default;
    };

    void search();
    void takeFound();
    /// Puts the rows together again.
    void gather();
    void addPlaces(std::vector<Row> &rows) const;
    void addActions(std::vector<Row> &rows) const;
    void addSaved(std::vector<Row> &rows) const;
    /// What a beginner may want to do, in plain words.
    void addTasks(std::vector<Row> &rows) const;
    static QString plain(const QString &text, bool isCode = false);
    bool isOf(Group group) const;
    void choose(const Row &row, bool reads);
    /// Marked words, safe to show whatever they are.
    QString marked(const rust::Vec<core::Span> &spans, bool isCode) const;

    Workspace *m_workspace = nullptr;
    bool m_open = false;
    bool m_placesOnly = false;
    bool m_talksOnly = false;
    bool m_begins = false;
    QString m_wanted;
    int m_current = -1;
    /// The person moved to the current row, so it stays while more is found.
    bool m_moved = false;
    /// Enter was pressed before the answer came.
    bool m_hurried = false;
    /// It was pressed to read.
    bool m_reads = false;
    bool m_learning = false;
    /// The text that the last answer was for.
    QString m_answered;
    std::vector<Row> m_talks;
    std::vector<Row> m_commands;
    std::vector<Row> m_rows;
    QColor m_accent;
    std::unique_ptr<QSocketNotifier> m_wake;
};
