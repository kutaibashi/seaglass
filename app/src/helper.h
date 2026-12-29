#pragma once

#include <QBasicTimer>
#include <QColor>
#include <QJsonObject>
#include <QNetworkAccessManager>
#include <QNetworkRequest>
#include <QObject>
#include <QPointer>
#include <QQuickTextDocument>
#include <QUrl>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>

#include "page.h"
#include "terminal_view.h"
#include "wallet.h"
#include "workspace.h"

/// Asks a model with the person's own key, or one on this computer. It sends
/// what it is given and nothing else, and what comes back is only text.
class Helper : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(Workspace *workspace MEMBER m_workspace)
    /// Where the answer is written.
    Q_PROPERTY(QQuickTextDocument *document MEMBER m_document)
    Q_PROPERTY(bool asking READ isAsking NOTIFY changed)
    /// It can't go on without a key.
    Q_PROPERTY(bool needsKey READ needsKey NOTIFY changed)
    Q_PROPERTY(bool answered READ isAnswered NOTIFY changed)
    /// What went wrong, in words for the person.
    Q_PROPERTY(QString problem READ problem NOTIFY changed)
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
    explicit Helper(QObject *parent = nullptr);

    bool isAsking() const { return m_asking; }
    bool needsKey() const { return m_needsKey; }
    bool isAnswered() const { return !m_answer.isEmpty(); }
    QString problem() const { return m_problem; }
    QVariantList codes() const { return m_marks.codes; }
    QVariantList signs() const { return m_marks.signs; }
    QVariantList bars() const { return m_marks.bars; }
    QVariantList lines() const { return m_marks.lines; }

    /// Forgets the last answer, and looks for the last command of a session.
    /// It comes with `found`.
    Q_INVOKABLE void begin(TerminalView *view);
    Q_INVOKABLE void ask(const QString &question, const QString &attached);
    Q_INVOKABLE void stop();
    /// Keeps the key for the address of the settings.
    Q_INVOKABLE void keepKey(const QString &key);
    Q_INVOKABLE void forgetKey();
    /// The code in a block of the answer.
    Q_INVOKABLE QString codeAt(int index) const;
    Q_INVOKABLE void copyCode(int index) const;
    Q_INVOKABLE void measure();

    /// The address of a model without what comes behind it. It isn't valid when
    /// others could read along on the way.
    static QUrl place(const QString &address);
    static QNetworkRequest request(const QUrl &place, const QString &model, const QByteArray &key);
    static QJsonObject body(const QUrl &place, const QString &model, const QString &question, const QString &attached);

Q_SIGNALS:
    void changed();
    void measured();
    void lookChanged();
    /// The last command with what it printed.
    void found(const QString &text);
    /// The wallet stayed shut, so the key is only known until the end.
    void keyNotKept();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    void take(const core::OutlineData &outline);
    void send();
    /// Looks into the wallet once for each address.
    void findKey();
    void read();
    void event(const QJsonObject &data);
    void finish(const QString &problem);
    QString fault(int status, const QByteArray &answer) const;
    void write();

    QPointer<Workspace> m_workspace;
    QPointer<QQuickTextDocument> m_document;
    QPointer<TerminalView> m_view;
    QNetworkAccessManager m_network;
    QPointer<QNetworkReply> m_reply;
    Wallet m_wallet;
    /// Counts the questions, so that no late answer comes to another one.
    quint32 m_turn = 0;
    bool m_asking = false;
    bool m_needsKey = false;
    QString m_question;
    QString m_attached;
    QString m_problem;
    QString m_answer;
    /// What came and is no whole line yet.
    QByteArray m_rest;
    bool m_ended = false;
    /// Of this address, and of no other.
    QString m_key;
    QUrl m_keyPlace;
    QUrl m_looked;

    /// The page isn't written again for each word.
    QBasicTimer m_soon;
    Page m_page;
    Page::Marks m_marks;
    QColor m_dim;
    QColor m_link;
    QColor m_code;
    double m_textSize = 0;
    bool m_naskh = false;
};
