#pragma once

#include <QObject>
#include <QPointer>

#include "pipe.h"

class Workspace;

/// Hears what a program in one of our sessions asks for: another session, a
/// page to show, or words for the person. Who asks is not believed but looked
/// up, so nobody else is heard.
class Inside : public QObject
{
    Q_OBJECT

public:
    enum class Wish { Open, Show, Say };
    /// The same numbers go through the pipe.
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

    explicit Inside(QObject *parent = nullptr);
    void setWorkspace(Workspace *workspace) { m_workspace = workspace; }

    /// Asks the window of this person. `line` is a command for a new session.
    static Answer ask(Wish wish, const QString &text, const QString &line);

private:
    Answer answer(int wish, const QString &text, const QString &line, uint process);

    QPointer<Workspace> m_workspace;
    Pipe m_pipe;
};
