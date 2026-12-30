#pragma once

#include <QObject>
#include <QStringList>

#include "pipe.h"

class QWindow;

/// Keeps one window for all starts. A later start hands its folder to the
/// first one and ends.
class OneWindow : public QObject
{
    Q_OBJECT

public:
    /// What Windows knows the program by.
    static QString name();

    explicit OneWindow(QObject *parent = nullptr);
    ~OneWindow() override;

    /// Whether this is the first, or the only one that answers.
    bool claim();
    /// Asks the first one to come forward, in a folder if one is given.
    bool handOver(const QString &folder, const QString &token);
    /// Asks it to run a command in a folder.
    bool handOver(const QString &folder, const QStringList &command, const QString &title, const QString &token);

    /// Brings a window before the person. Windows has no word for their wish.
    static void raise(QWindow *window, const QString &token);

Q_SIGNALS:
    /// The folder is empty when only the window is wanted.
    void wanted(const QString &folder, const QString &token);
    void commandWanted(const QString &folder, const QStringList &command, const QString &title, const QString &token);

private:
    Pipe m_pipe;
    /// Only the first can make it.
    void *m_first = nullptr;
};
