#pragma once

#include <QAbstractListModel>
#include <QBasicTimer>
#include <QHash>
#include <QPointer>
#include <QSocketNotifier>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <optional>
#include <vector>

#include "colours.h"
#include "workspace.h"

/// What changed in the files around a session, row by row: each file, and below
/// it its lines while it is open.
class ChangesModel : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace WRITE setWorkspace NOTIFY workspaceChanged)
    Q_PROPERTY(bool open READ isOpen NOTIFY opened)
    /// The session it stands beside, or 0.
    Q_PROPERTY(int host READ host NOTIFY opened)
    /// The person sees it. Only then it looks for news.
    Q_PROPERTY(bool watched READ isWatched WRITE setWatched NOTIFY watchedChanged)
    Q_PROPERTY(ChangesModel::Since since READ since WRITE setSince NOTIFY opened)
    /// There is a conversation to look back to.
    Q_PROPERTY(bool hasTalk READ hasTalk NOTIFY changed)
    Q_PROPERTY(Talk talk MEMBER m_talk NOTIFY changed)
    Q_PROPERTY(ChangesModel::State state READ state NOTIFY changed)
    /// The project's folder.
    Q_PROPERTY(QString root READ root NOTIFY changed)
    Q_PROPERTY(int files READ files NOTIFY changed)
    /// There are more files.
    Q_PROPERTY(bool cut READ isCut NOTIFY changed)
    Q_PROPERTY(int added READ added NOTIFY changed)
    Q_PROPERTY(int removed READ removed NOTIFY changed)
    /// The highest number of a line.
    Q_PROPERTY(int highest READ highest NOTIFY changed)
    /// How many notes wait for the message.
    Q_PROPERTY(int notes READ notes NOTIFY changed)

public:
    enum class Since { Commit, Talk };
    Q_ENUM(Since)
    /// The first ones are those of `core::ChangesState`.
    enum class State { Shown, NoGit, NotKept, Foreign, Failed, NoTalk, Looking };
    Q_ENUM(State)
    enum class Kind { File, Gap, Same, Added, Removed, Cut, Note };
    Q_ENUM(Kind)

    /// A part of a line of code that has a colour.
    struct Part
    {
        int from = 0;
        int length = 0;
        Token token = Token::Word;

        bool operator==(const Part &) const = default;
    };

    struct Row
    {
        Kind kind = Kind::File;
        /// Of a note only when its lines are not above it, and with their place.
        QString path;
        /// Of a line or a note. Of a file, what happened to it in a word.
        QString text;
        /// Of a line. Of a note, which one it is.
        int number = 0;
        int added = 0;
        int removed = 0;
        bool open = false;
        /// Of a line that changed.
        std::vector<Part> parts = {};

        bool operator==(const Row &) const = default;
    };

    using QAbstractListModel::QAbstractListModel;

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    void setWorkspace(Workspace *workspace);
    bool isOpen() const { return m_host > 0; }
    int host() const { return m_host; }
    bool isWatched() const { return m_poll.isActive(); }
    void setWatched(bool watched);
    Since since() const { return m_since; }
    void setSince(Since since);
    bool hasTalk() const { return m_hasTalk; }
    State state() const { return m_state; }
    QString root() const { return m_root; }
    int files() const { return static_cast<int>(m_files.size()); }
    bool isCut() const { return m_cut; }
    int added() const { return m_added; }
    int removed() const { return m_removed; }
    int highest() const { return m_highest; }
    int notes() const { return static_cast<int>(m_notes.size()); }
    const std::vector<Row> &rows() const { return m_rows; }

    Q_INVOKABLE void openFor(int session);
    Q_INVOKABLE void close();
    /// Shows or hides the lines of the file that a row belongs to. Returns the
    /// row of the file.
    Q_INVOKABLE int toggle(int row);
    /// Opens the file in the editor, at that line.
    Q_INVOKABLE void edit(int row) const;
    Q_INVOKABLE void copy(int from, int to) const;
    /// A line as styled text, with its parts in the colours of a tint.
    Q_INVOKABLE static QString painted(const QString &line, const QVariantList &parts, int tint, bool night);

    /// The lines from one row to another, as far as they are of one file: its
    /// `path`, their `place` and `keys`, and what a note about them needs. Empty
    /// when the first row is no line.
    Q_INVOKABLE QVariantMap lines(int from, int to) const;
    Q_INVOKABLE void addNote(const QVariantMap &lines, const QString &text);
    /// Without a text, it is gone.
    Q_INVOKABLE void setNote(int note, const QString &text);
    Q_INVOKABLE void forgetNotes();
    /// Whether a note is read from the right.
    Q_INVOKABLE static bool startsRight(const QString &text);
    /// Its text, so that every line of it begins on its own side.
    Q_INVOKABLE static QString fromItsSide(const QString &text);
    /// All of them for Claude, each with its place and its lines.
    Q_INVOKABLE QString message() const;

Q_SIGNALS:
    void workspaceChanged();
    void opened();
    void watchedChanged();
    void changed();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    struct File
    {
        Row head;
        std::vector<Row> lines;
        /// The person has not said whether it should be open.
        bool opensItself = true;
        bool there = true;
    };

    struct Note
    {
        QString path;
        /// The numbers of its lines.
        QString place;
        /// The lines, with their signs.
        QString code;
        /// The last one.
        Kind kind = Kind::Same;
        int number = 0;
        QString line;
        QString text;
    };

    void ask();
    void take();
    void forget();
    void readNotes();
    void keepNotes();
    void arrange();
    void become(std::vector<Row> rows);

    QPointer<Workspace> m_workspace;
    std::optional<rust::Box<core::Differ>> m_differ;
    std::unique_ptr<QSocketNotifier> m_wake;
    QBasicTimer m_poll;
    /// Counts what was asked for, so that no answer comes to the wrong one.
    quint32 m_turn = 0;
    int m_host = 0;
    QString m_folder;
    Talk m_talk;
    Since m_since = Since::Commit;
    bool m_hasTalk = false;
    State m_state = State::Looking;
    QString m_root;
    std::vector<File> m_files;
    std::vector<Row> m_rows;
    std::vector<Note> m_notes;
    /// What the person opened or closed.
    QHash<QString, bool> m_chosen;
    bool m_cut = false;
    int m_added = 0;
    int m_removed = 0;
    int m_highest = 0;
};
