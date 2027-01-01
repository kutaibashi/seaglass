#pragma once

#include <QAbstractListModel>
#include <QString>
#include <QStringList>
#include <QtQml/qqmlregistration.h>

#include <vector>

#include "bridge/src/lib.rs.h"

/// One line in the list of calls, or in the conversation behind one of them.
struct CallLine
{
    Q_GADGET
    QML_VALUE_TYPE(callLine)
    /// See `CallLines::Kind`.
    Q_PROPERTY(int kind MEMBER kind)
    /// The command of the AI it is about, and its name.
    Q_PROPERTY(QString assistant MEMBER assistant)
    Q_PROPERTY(QString name MEMBER name)
    Q_PROPERTY(QString title MEMBER title)
    /// Below the title, or what was said as Markdown.
    Q_PROPERTY(QString text MEMBER text)
    /// When it was, or how long it took.
    Q_PROPERTY(QString time MEMBER time)
    /// Of a call, as in `Workspace::State`.
    Q_PROPERTY(int state_ MEMBER state)
    /// What lies under it is shown.
    Q_PROPERTY(bool open MEMBER open)
    Q_PROPERTY(QStringList details MEMBER details)

public:
    /// What makes it the same line as before.
    QString key;
    int kind = 0;
    QString assistant;
    QString name;
    QString title;
    QString text;
    QString time;
    int state = 0;
    bool open = false;
    QStringList details;
    /// Of a call: the conversation behind it.
    core::CallName call;
    /// Of a message: where it stands.
    quint64 place = 0;

    bool operator==(const CallLine &) const = default;
};

/// These lines for the window. Told what they should be, they change one by one,
/// so that whatever shows a line lives as long as the line does.
class CallLines : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("The calls have these lists.")

public:
    enum class Kind {
        /// A message of the person, with the calls that began then under it.
        Group,
        Call,
        /// Who speaks from here on.
        Who,
        Asked,
        Said,
        Answer,
        Steps,
        /// What it does at the moment.
        Now,
        /// It ended without an answer.
        Ended,
    };
    Q_ENUM(Kind)

    using QAbstractListModel::QAbstractListModel;

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    /// Nothing for a line that is not there.
    const CallLine *at(int row) const;
    void become(std::vector<CallLine> lines);

private:
    std::vector<CallLine> m_lines;
};
