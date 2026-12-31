#pragma once

#include <QObject>
#include <QPointer>
#include <QSocketNotifier>
#include <QStringList>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <optional>

#include "workspace.h"

/// What a session is about for somebody who doesn't see it: the last words of its
/// conversation or the last lines it printed, what happened while the person was
/// away, and the pictures they sent. Conversations are read by another thread, so
/// their part comes a moment later.
class Recent : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace NOTIFY workspaceChanged REQUIRED)
    /// The one it is about now, or 0.
    Q_PROPERTY(int session READ session NOTIFY changed)
    /// What the person said last, and the end of what Claude said.
    Q_PROPERTY(QString asked READ asked NOTIFY changed)
    Q_PROPERTY(QString said READ said NOTIFY changed)
    /// The last lines, where there is no conversation.
    Q_PROPERTY(QStringList lines READ lines NOTIFY changed)
    /// Since the person left: how long that was, what happened, how many files
    /// Claude wrote to and how many commands it ran.
    Q_PROPERTY(QString away READ away NOTIFY changed)
    Q_PROPERTY(QString event READ event NOTIFY changed)
    /// It asks something, or it failed.
    Q_PROPERTY(bool asks READ asks NOTIFY changed)
    Q_PROPERTY(bool failed READ failed NOTIFY changed)
    /// It was Claude, not a command.
    Q_PROPERTY(bool claude READ claude NOTIFY changed)
    Q_PROPERTY(int files READ files NOTIFY changed)
    Q_PROPERTY(int commands READ commands NOTIFY changed)
    /// An address that holds all of the picture, or empty.
    Q_PROPERTY(QString picture READ picture NOTIFY changed)
    /// Everything the person said in the conversation, the last one first: `place`,
    /// `when` and `text`.
    Q_PROPERTY(QVariantList messages READ messages NOTIFY changed)
    /// The answer to the last question is there.
    Q_PROPERTY(bool known READ known NOTIFY changed)

public:
    using QObject::QObject;

    int session() const { return m_session; }
    QString asked() const { return m_asked; }
    QString said() const { return m_said; }
    QStringList lines() const { return m_lines; }
    QString away() const { return m_away; }
    QString event() const { return m_event; }
    bool asks() const { return m_asks; }
    bool failed() const { return m_failed; }
    bool claude() const { return m_claude; }
    int files() const { return m_files; }
    int commands() const { return m_commands; }
    QString picture() const { return m_picture; }
    QVariantList messages() const { return m_messages; }
    bool known() const { return m_known; }

    /// Tells what a session is about.
    Q_INVOKABLE void look(int session);
    /// Tells what a conversation is about that no session holds.
    Q_INVOKABLE void read(const QString &account, const QString &conversation);
    /// Lists what the person said in the conversation there. What is known of it
    /// stays until the answer comes.
    Q_INVOKABLE void list(int session);
    /// Tells what happened there while the person was away.
    Q_INVOKABLE void tell(int session);
    /// Finds the picture that the conversation there calls `[Image #number]`.
    Q_INVOKABLE void find(int session, int number);
    Q_INVOKABLE void forget();

    /// So many minutes in words. Unlike `Workspace::sinceWords`, it doesn't say that
    /// they were the last ones.
    static QString lasting(int minutes);
    /// How long something took. Nothing for what was quick.
    static QString took(int seconds);

Q_SIGNALS:
    void workspaceChanged();
    void changed();

private:
    /// Begins with another session, and with nothing known. Tells whether it has a
    /// conversation that can be read.
    std::optional<core::ConversationData> begin(int session);
    bool open();
    void take();

    QPointer<Workspace> m_workspace;
    std::optional<rust::Box<core::Recent>> m_recent;
    std::unique_ptr<QSocketNotifier> m_wake;
    /// Counts what was asked for, so that no answer comes to the wrong question.
    quint32 m_turn = 0;
    int m_session = 0;
    QString m_asked;
    QString m_said;
    QStringList m_lines;
    QString m_away;
    QString m_event;
    QString m_picture;
    QVariantList m_messages;
    bool m_known = false;
    int m_files = 0;
    int m_commands = 0;
    bool m_asks = false;
    bool m_failed = false;
    bool m_claude = false;
};
