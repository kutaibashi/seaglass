#pragma once

#include <QObject>
#include <QPointer>
#include <QQuickItem>
#include <QQuickTextDocument>
#include <QSet>
#include <QtQml/qqmlregistration.h>

#include "terminal_view.h"
#include "workspace.h"

/// What the box for commands does besides writing: it hands over what is Bash's,
/// and knows what the person may want to run.
class CommandLine : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)
    Q_PROPERTY(int session MEMBER m_session NOTIFY sessionChanged)
    Q_PROPERTY(TerminalView *view MEMBER m_view NOTIFY viewChanged)
    /// Where it is written.
    Q_PROPERTY(QQuickItem *field READ field WRITE setField NOTIFY fieldChanged)
    /// What fits, the likeliest first: `line`, `shown` and `isFile`.
    Q_PROPERTY(QVariantList guesses READ guesses NOTIFY guessesChanged)

public:
    using QObject::QObject;

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);
    QQuickItem *field() const { return m_field; }
    void setField(QQuickItem *field);
    QVariantList guesses() const { return m_guesses; }

    /// Looks for what could go on like this. What was found before stays as far
    /// as it fits.
    Q_INVOKABLE void guess(const QString &line);
    Q_INVOKABLE void forget();
    Q_INVOKABLE void run(const QString &line);
    /// Lets it stand at the prompt.
    Q_INVOKABLE void put(const QString &line);

    bool eventFilter(QObject *field, QEvent *event) override;

Q_SIGNALS:
    void workspaceChanged();
    void sessionChanged();
    void viewChanged();
    void fieldChanged();
    void guessesChanged();
    /// The person goes on in Bash.
    void left();

private:
    bool isBashs(const QKeyEvent &event);
    void setGuesses(const QVariantList &guesses);

    QPointer<Workspace> m_workspace;
    QPointer<TerminalView> m_view;
    QPointer<QQuickItem> m_field;
    int m_session = 0;
    QString m_asked;
    /// Nobody waits for an answer.
    bool m_quiet = true;
    QVariantList m_guesses;
    /// Keys that went to Bash and are still down.
    QSet<quint32> m_passed;
};
