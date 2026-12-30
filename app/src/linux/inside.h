#pragma once

#include <QDBusConnection>
#include <QDBusContext>
#include <QObject>
#include <QPointer>

class Workspace;

/// Hears what a program in one of our sessions asks for: another session, a
/// page to show, or words for the person. Who asks is not believed but looked
/// up, so nobody else is heard.
class Inside : public QObject, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "io.github.kutaibashi.Seaglass.Inside")

public:
    enum class Wish { Open, Show, Say };
    /// The same numbers go over the bus.
    enum class Answer {
        Done,
        /// The person has not allowed it.
        Off,
        /// It runs in none of our sessions.
        Outside,
        /// It asked too often.
        Many,
        /// There is no such folder or page, or there are no words.
        Wrong,
        /// There is no window.
        Nobody,
    };

    explicit Inside(QDBusConnection bus = QDBusConnection::sessionBus(), QObject *parent = nullptr);
    void setWorkspace(Workspace *workspace) { m_workspace = workspace; }

    /// Asks the window of this person. `line` is a command for a new session.
    static Answer ask(Wish wish, const QString &text, const QString &line);

public Q_SLOTS:
    Q_SCRIPTABLE int Ask(int wish, const QString &text, const QString &line);

private:
    QPointer<Workspace> m_workspace;
};
