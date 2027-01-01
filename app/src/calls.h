#pragma once

#include <QBasicTimer>
#include <QHash>
#include <QList>
#include <QObject>
#include <QPointer>
#include <QSet>
#include <QSocketNotifier>
#include <QUrl>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <optional>
#include <vector>

#include "call_count.h"
#include "call_lines.h"
#include "workspace.h"

/// The AIs that were called in a conversation, and what was said with each of them.
class Calls : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)
    Q_PROPERTY(bool open READ isOpen NOTIFY opened)
    /// The session it stands beside, or 0.
    Q_PROPERTY(int host READ host NOTIFY opened)
    /// The session that holds the conversation, or 0.
    Q_PROPERTY(int session READ session NOTIFY opened)
    /// The person sees it. Only then it looks for more.
    Q_PROPERTY(bool watched READ isWatched WRITE setWatched NOTIFY watchedChanged)
    Q_PROPERTY(CallLines *list READ list CONSTANT)
    Q_PROPERTY(CallLines *talk READ talk CONSTANT)
    /// How often each AI was called, and all of them together.
    Q_PROPERTY(QList<CallCount> counts READ counts NOTIFY changed)
    Q_PROPERTY(int all READ all NOTIFY changed)
    /// The command of the only AI whose calls are listed, or empty.
    Q_PROPERTY(QString only READ only WRITE setOnly NOTIFY changed)
    /// One conversation is shown instead of the list.
    Q_PROPERTY(bool inTalk READ isInTalk NOTIFY changed)
    /// The call behind that conversation.
    Q_PROPERTY(CallLine call READ call NOTIFY changed)
    /// Where "back" leads: to the list, or to the conversation that made this call.
    Q_PROPERTY(QString before READ before NOTIFY changed)
    /// What there is to say when there is nothing to show.
    Q_PROPERTY(QString note READ note NOTIFY changed)
    /// Who gets the answer.
    Q_PROPERTY(QString foot READ foot NOTIFY changed)
    /// Offers to go on with this conversation, or empty while it runs.
    Q_PROPERTY(QString goesOn READ goesOn NOTIFY changed)
    /// The line in the conversation where its answer begins, or what it does now.
    Q_PROPERTY(int outcome READ outcome NOTIFY changed)
    /// The address of a link that names another one, until it is answered.
    Q_PROPERTY(QString asked READ asked NOTIFY askedChanged)

public:
    explicit Calls(QObject *parent = nullptr);

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);
    bool isOpen() const { return m_open; }
    int host() const { return m_host; }
    int session() const { return m_session; }
    bool isWatched() const { return m_poll.isActive(); }
    void setWatched(bool watched);
    CallLines *list() { return &m_list; }
    CallLines *talk() { return &m_talk; }
    QList<CallCount> counts() const { return m_counts; }
    int all() const { return static_cast<int>(m_calls.calls.size()); }
    QString only() const { return m_only; }
    void setOnly(const QString &assistant);
    bool isInTalk() const { return !m_path.empty(); }
    CallLine call() const { return m_path.empty() ? CallLine() : m_path.back(); }
    QString before() const;
    QString note() const;
    QString foot() const;
    QString goesOn() const;
    int outcome() const { return m_outcome; }
    QString asked() const { return m_asked; }

    /// Lists the calls of the conversation in a session, beside it or another one.
    /// Returns false when there is none.
    Q_INVOKABLE bool openFor(int session, int host);
    /// The same for a conversation that is not open, beside a session.
    Q_INVOKABLE void openTalk(int host, const QString &account, const QString &conversation);
    Q_INVOKABLE void close();
    /// Does what a line in sight is there for: opens a call, or shows what lies under
    /// it or no longer.
    Q_INVOKABLE void press(int line);
    /// Leads back by one step. Returns false in the list.
    Q_INVOKABLE bool back();
    /// Opens the conversation in a session of its own, where the person can go on with
    /// it once they press Enter.
    Q_INVOKABLE void goOn();
    Q_INVOKABLE void follow(const QString &address, const QString &text);
    /// Answers what `asked` asks.
    Q_INVOKABLE void answer(bool opens);

Q_SIGNALS:
    void workspaceChanged();
    void opened();
    void watchedChanged();
    void changed();
    void askedChanged();
    /// The list or another conversation is shown.
    void turned();
    /// A link leads to a Markdown file.
    void pageWanted(const QUrl &file);

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    /// Opens the calls of a conversation. `session` is the one that holds it, or 0.
    void begin(int host, int session, const QString &account, const QString &conversation);
    void enter(const CallLine &call);
    /// Nothing is known of the conversation yet.
    void forget();
    /// Something else is shown now.
    void turn();
    /// What was read counts no longer.
    void renew();
    /// The person may have turned it on or off in the settings.
    void heed();
    /// Looks for news.
    void look();
    void ask();
    void take();
    void show();
    void showList();
    void showTalk();
    /// Where the files of the session stand beside which it is.
    QString placeOfHost() const;
    void openPlaceOf(const QUrl &address, int line);

    QPointer<Workspace> m_workspace;
    std::optional<rust::Box<core::Called>> m_called;
    std::unique_ptr<QSocketNotifier> m_wake;
    QBasicTimer m_poll;
    /// Until it says that it is still reading.
    QBasicTimer m_patience;
    bool m_isLate = false;
    bool m_follows = true;
    /// Counts what was shown, so that no answer comes to the wrong one.
    quint32 m_turn = 0;
    bool m_open = false;
    int m_host = 0;
    int m_session = 0;
    QString m_account;
    QString m_conversation;

    CallLines m_list;
    core::CalledData m_calls;
    QList<CallCount> m_counts;
    QString m_only;
    /// Whether the calls of a message are shown, by the place of the message.
    QHash<quint64, bool> m_unfolded;

    CallLines m_talk;
    /// The calls that led to the conversation in sight, which is the last one.
    std::vector<CallLine> m_path;
    core::CalledData m_read;
    /// The lines there that show what lies under them.
    QSet<QString> m_shown;
    int m_outcome = -1;

    QString m_asked;
    QUrl m_askedUrl;
};
