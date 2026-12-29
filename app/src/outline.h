#pragma once

#include <QAbstractListModel>
#include <QColor>
#include <QPointer>
#include <QtQml/qqmlregistration.h>

#include <vector>

#include "terminal_view.h"

/// The commands of a session, each with what it printed folded away. With words
/// to look for, only the lines that have them are there.
class Outline : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(TerminalView *view READ view WRITE setView NOTIFY viewChanged)
    /// Whether somebody looks at it. It is empty while nobody does.
    Q_PROPERTY(bool open READ isOpen WRITE setOpen NOTIFY openChanged)
    /// The output has come.
    Q_PROPERTY(bool ready READ isReady NOTIFY openChanged)
    Q_PROPERTY(QString wanted READ wanted WRITE setWanted NOTIFY wantedChanged)
    Q_PROPERTY(int current READ current WRITE setCurrent NOTIFY currentChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    /// What was looked for stands out in this colour.
    Q_PROPERTY(QColor accent MEMBER m_accent NOTIFY accentChanged)

public:
    enum Role { CommandRole = Qt::UserRole + 1, TextRole, PlainRole, FoldedRole, ManyRole, FailedRole, RightRole };

    using QAbstractListModel::QAbstractListModel;

    TerminalView *view() const { return m_view; }
    void setView(TerminalView *view);
    bool isOpen() const { return m_open; }
    void setOpen(bool open);
    bool isReady() const { return m_ready; }
    QString wanted() const { return m_wanted; }
    void setWanted(const QString &wanted);
    int current() const { return m_current; }
    void setCurrent(int current);
    int count() const { return static_cast<int>(m_rows.size()); }

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    /// Shows what a command printed, or folds it away.
    Q_INVOKABLE void fold(int row, bool folded);
    Q_INVOKABLE void turn(int row);
    /// Goes to where this is in the session.
    Q_INVOKABLE void go(int row);

Q_SIGNALS:
    void viewChanged();
    void openChanged();
    void wantedChanged();
    void currentChanged();
    void countChanged();
    void accentChanged();
    /// The session shows what was chosen.
    void gone();

private:
    struct Section
    {
        quint32 row = 0;
        QString line;
        bool failed = false;
        bool folded = true;
        std::vector<std::pair<quint32, QString>> lines;
    };
    /// A row of the list: a command, or a line of what it printed.
    struct Row
    {
        std::size_t section = 0;
        /// -1 for the command itself.
        int line = -1;
        /// How many lines it has that fit.
        int many = 0;
        QString text;
    };

    void take(const core::OutlineData &outline);
    void gather();

    QPointer<TerminalView> m_view;
    bool m_open = false;
    bool m_ready = false;
    QString m_wanted;
    int m_current = -1;
    QColor m_accent;
    std::vector<Section> m_sections;
    std::vector<Row> m_rows;
};
