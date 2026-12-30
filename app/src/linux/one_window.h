#pragma once

#include <QDBusConnection>
#include <QObject>
#include <QStringList>
#include <QVariantMap>

class QWindow;

/// Keeps one window for all starts. A later start hands its folder to the
/// first one and ends.
class OneWindow : public QObject
{
    Q_OBJECT
    // The desktop knows how to start a program that listens to this.
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.Application")

public:
    /// Where it is found.
    static QString name();
    static QString path();

    explicit OneWindow(const QDBusConnection &bus = QDBusConnection::sessionBus(), QObject *parent = nullptr);

    /// Whether this is the first, or the only one that answers.
    bool claim();
    /// Asks the first one to come forward, in a folder if one is given.
    bool handOver(const QString &folder, const QString &token);
    /// Asks it to run a command in a folder.
    bool handOver(const QString &folder, const QStringList &command, const QString &title, const QString &token);

    /// Brings a window before the person. The token says that they wished it.
    static void raise(QWindow *window, const QString &token);

public Q_SLOTS:
    Q_SCRIPTABLE void Activate(const QVariantMap &details);
    Q_SCRIPTABLE void Open(const QStringList &places, const QVariantMap &details);
    Q_SCRIPTABLE void ActivateAction(const QString &action, const QVariantList &values, const QVariantMap &details);

Q_SIGNALS:
    /// The folder is empty when only the window is wanted.
    void wanted(const QString &folder, const QString &token);
    void commandWanted(const QString &folder, const QStringList &command, const QString &title, const QString &token);

private:
    bool ask(const char *what, const QVariantList &values, const QString &token);

    QDBusConnection m_bus;
};
