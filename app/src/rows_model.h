#pragma once

#include <QAbstractListModel>
#include <QString>
#include <QtQml/qqmlregistration.h>

#include <vector>

#include "call_count.h"

/// A list for the window. Told what it should be, it changes row by row, so
/// that whatever shows a row lives as long as the row does.
class RowsModel : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("The workspace has these lists.")

public:
    enum class Kind { Session, Project, Other };
    Q_ENUM(Kind)

    struct Row
    {
        Kind kind = Kind::Session;
        int id = 0;
        /// 0 for "Other".
        int project = 0;
        QString projectName;
        QString title;
        /// The name the person gave, or that of a project.
        QString name;
        /// As in `core::StateKind`.
        int state = 0;
        QString word;
        /// Something ended there that nobody has seen yet.
        bool unread = false;
        /// An AI has finished its reply here and was asked nothing since.
        bool done = false;
        /// Something happened there while the person was away.
        bool away = false;
        /// Of a project: its sessions are not listed, and how many it has. Its
        /// state is then that of the one that matters most.
        bool folded = false;
        int count = 0;
        bool claude = false;
        /// An AI whose conversations can be read.
        bool talks = false;
        /// The AI in it: the command that starts it, how it is called, and its
        /// profile in words, or empty.
        QString assistant;
        QString assistantName;
        QString profile;
        QString folder;
        bool offersProject = false;
        /// The output of a project's sessions is saved.
        bool keeps = true;
        /// Of a session: only if it is another one than that of its project.
        QString branch;
        /// It is on a server, which then stands in the place of the branch.
        bool onServer = false;
        /// What was said there last, or what the AI does or asks.
        QString words;
        /// Where it serves pages on this computer, or empty.
        QString address;
        /// What it printed last, if the person wants that.
        QString line;
        /// The command that ran last, unless the title says it.
        QString last;
        /// How long it has stood like this, in words, or empty.
        QString since;
        /// Its place among all sessions from 1 to 9, for the keys that go there,
        /// or 0.
        int number = 0;
        /// How far its program is in percent, or -1.
        int progress = -1;
        bool progressFailed = false;
        /// That of its project, counted from 1, or 0 for none.
        int colour = 0;
        /// The account of Claude Code: of a project the folder chosen for it, of
        /// a session the name of the one in use, where there are several.
        QString account;
        /// How full its conversation is, in percent. 0 when nobody knows.
        int full = 0;
        /// The AIs that were called in it.
        QList<CallCount> calls;

        bool operator==(const Row &) const = default;
    };

    using QAbstractListModel::QAbstractListModel;

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    const std::vector<Row> &rows() const { return m_rows; }
    void become(const std::vector<Row> &rows);

private:
    std::vector<Row> m_rows;
};
