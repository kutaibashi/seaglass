#pragma once

#include <QBasicTimer>
#include <QClipboard>
#include <QColor>
#include <QObject>
#include <QPointer>
#include <QQuickTextDocument>
#include <QSocketNotifier>
#include <QUrl>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

#include <memory>
#include <optional>
#include <vector>

#include "page.h"
#include "workspace.h"

/// Claude's replies in one conversation, one at a time, as a page. Or a Markdown
/// file.
class Reading : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace READ workspace WRITE setWorkspace NOTIFY workspaceChanged)
    /// Where the page is written.
    Q_PROPERTY(QQuickTextDocument *document READ document WRITE setDocument NOTIFY documentChanged)
    Q_PROPERTY(bool open READ isOpen NOTIFY opened)
    /// The session it stands beside, or 0.
    Q_PROPERTY(int host READ host NOTIFY opened)
    /// The person sees it. Only then it looks for more.
    Q_PROPERTY(bool watched READ isWatched WRITE setWatched NOTIFY watchedChanged)
    /// The person has scrolled, so another reply must not take its place.
    Q_PROPERTY(bool scrolled MEMBER m_scrolled WRITE setScrolled NOTIFY heldChanged)
    // What is chosen in the document.
    Q_PROPERTY(int selectionStart MEMBER m_from WRITE setSelectionStart NOTIFY heldChanged)
    Q_PROPERTY(int selectionEnd MEMBER m_to WRITE setSelectionEnd NOTIFY heldChanged)
    /// Where the page stands, and where it should when it is another one.
    Q_PROPERTY(double position MEMBER m_position NOTIFY heldChanged)
    Q_PROPERTY(double start MEMBER m_start NOTIFY turned)
    /// The file on the page, or empty for replies.
    Q_PROPERTY(QString file READ file NOTIFY opened)
    Q_PROPERTY(Reading::State state READ state NOTIFY changed)
    Q_PROPERTY(QString question READ question NOTIFY changed)
    Q_PROPERTY(QString time READ time NOTIFY changed)
    Q_PROPERTY(bool hasOlder READ hasOlder NOTIFY changed)
    Q_PROPERTY(bool hasNewer READ hasNewer NOTIFY changed)
    /// There is a newer reply than the one the person is reading.
    Q_PROPERTY(bool newWaits READ newWaits NOTIFY changed)
    Q_PROPERTY(bool cut READ isCut NOTIFY changed)
    /// The address of a link that names another one, until it is answered.
    Q_PROPERTY(QString asked READ asked NOTIFY askedChanged)
    // Around the text. See `Page::Marks`.
    Q_PROPERTY(QVariantList codes READ codes NOTIFY measured)
    Q_PROPERTY(QVariantList signs READ signs NOTIFY measured)
    Q_PROPERTY(QVariantList bars READ bars NOTIFY measured)
    Q_PROPERTY(QVariantList lines READ lines NOTIFY measured)
    Q_PROPERTY(QColor dim MEMBER m_dim NOTIFY lookChanged)
    Q_PROPERTY(QColor link MEMBER m_link NOTIFY lookChanged)
    Q_PROPERTY(QColor code MEMBER m_code NOTIFY lookChanged)
    Q_PROPERTY(double textSize MEMBER m_textSize NOTIFY lookChanged)
    Q_PROPERTY(bool naskh MEMBER m_naskh NOTIFY lookChanged)

public:
    enum class State {
        /// Nothing was read yet.
        Looking,
        /// Claude Code has no file of the conversation, or the file is gone.
        Unsaved,
        NoReply,
        Shown,
    };
    Q_ENUM(State)

    explicit Reading(QObject *parent = nullptr);

    Workspace *workspace() const { return m_workspace; }
    void setWorkspace(Workspace *workspace);
    QQuickTextDocument *document() const { return m_document; }
    void setDocument(QQuickTextDocument *document);
    bool isOpen() const { return m_open; }
    int host() const { return m_host; }
    bool isWatched() const { return m_poll.isActive(); }
    void setWatched(bool watched);
    void setScrolled(bool scrolled);
    void setSelectionStart(int position);
    void setSelectionEnd(int position);
    State state() const { return m_state; }
    /// A file name keeps its order in any language.
    QString question() const { return m_file.isEmpty() ? m_question : QChar(0x200e) + m_question; }
    QString time() const { return m_time; }
    QString file() const { return m_file; }
    /// For a file, the page before.
    bool hasOlder() const { return m_file.isEmpty() ? m_index + 1 < m_replies.size() : !m_before.empty(); }
    bool hasNewer() const { return m_index > 0 && m_index < m_replies.size(); }
    bool newWaits() const { return m_newWaits; }
    bool isCut() const { return m_page.isCut(); }
    QString asked() const { return m_asked; }
    QVariantList codes() const { return m_marks.codes; }
    QVariantList signs() const { return m_marks.signs; }
    QVariantList bars() const { return m_marks.bars; }
    QVariantList lines() const { return m_marks.lines; }

    /// Opens the conversation of a session. Returns false when it has none.
    Q_INVOKABLE bool openFor(int session);
    /// The same with the reply to the message that ends at `place`.
    Q_INVOKABLE bool openAt(int session, double place);
    /// Opens any conversation beside a session. `session` is the one that holds
    /// the conversation, or 0.
    Q_INVOKABLE void openTalk(int host, int session, const QString &account, const QString &conversation,
                              const QString &folder);
    /// Opens a Markdown file beside a session.
    Q_INVOKABLE void openFile(int host, const QUrl &file);
    /// Opens the file on the page in the editor.
    Q_INVOKABLE void edit() const;
    Q_INVOKABLE void close();
    Q_INVOKABLE void older();
    Q_INVOKABLE void newer();
    Q_INVOKABLE void toNewest();
    /// Looks where everything stands, after the text was laid out anew.
    Q_INVOKABLE void measure();
    /// Copies what is chosen, as plain text.
    Q_INVOKABLE void copy() const;
    /// Copies a block of code.
    Q_INVOKABLE void copyCode(int index) const;
    /// Where a link leads, safe to show.
    Q_INVOKABLE QString addressOf(const QString &link) const;
    Q_INVOKABLE void follow(const QString &link);
    /// Answers what `asked` asks.
    Q_INVOKABLE void answer(bool opens);

Q_SIGNALS:
    void workspaceChanged();
    void documentChanged();
    void opened();
    void watchedChanged();
    void heldChanged();
    void changed();
    void askedChanged();
    void measured();
    void lookChanged();
    /// Another reply is on the page.
    void turned();
    // Around a change of the text.
    void writing();
    void written();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    struct Reply
    {
        quint64 place = 0;
        QString question;
        qint64 at = 0;
        QString text;
    };

    /// A page that led to a file.
    struct Before
    {
        int session = 0;
        core::ConversationData talk;
        QString file;
        quint64 place = 0;
        quint32 most = 2;
        double position = 0;
    };

    QTextDocument *text() const;
    bool holdsSelection() const { return m_from < m_to; }
    void begin(int host, int session, const core::ConversationData &talk, const QString &file = {});
    void back();
    void open(const QUrl &address, int line);
    void forget();
    /// Looks for news of the conversation.
    void look();
    void ask();
    void take();
    /// Puts the reply on the page that should be there now.
    void settle();
    void turnTo(std::size_t index);
    void show(const Reply &reply);
    void write();
    /// What is chosen with the mouse can be pasted elsewhere at once. Others
    /// get it as plain text, too.
    void cleanSelection();

    QPointer<Workspace> m_workspace;
    QPointer<QQuickTextDocument> m_document;
    std::optional<rust::Box<core::Reader>> m_reader;
    std::unique_ptr<QSocketNotifier> m_wake;
    QBasicTimer m_poll;
    /// After the person let go of the page or took hold of it.
    QBasicTimer m_settle;
    /// Counts what was opened, so that no answer comes to the wrong one.
    quint32 m_turn = 0;
    bool m_open = false;
    int m_host = 0;
    /// The session whose conversation it follows, or 0.
    int m_session = 0;
    QString m_account;
    QString m_conversation;
    QString m_folder;
    QString m_file;
    std::vector<Before> m_before;

    /// The newest first.
    std::vector<Reply> m_replies;
    bool m_all = false;
    quint32 m_most = 2;
    /// The newest reply is wanted, whichever that is.
    bool m_follows = true;
    std::size_t m_index = 0;
    // What is on the page.
    quint64 m_place = 0;
    /// The person comes back to that place.
    bool m_returns = false;
    /// The reply to the message there is wanted.
    std::optional<quint64> m_after;
    QString m_shown;
    QString m_question;
    QString m_time;
    State m_state = State::Looking;
    bool m_newWaits = false;

    bool m_scrolled = false;
    double m_position = 0;
    double m_start = 0;
    int m_from = 0;
    int m_to = 0;
    Page m_page;
    Page::Marks m_marks;
    QString m_asked;
    QUrl m_askedUrl;
    QColor m_dim;
    QColor m_link;
    QColor m_code;
    double m_textSize = 0;
    bool m_naskh = false;
};
