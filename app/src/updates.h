#pragma once

#include <QBasicTimer>
#include <QDateTime>
#include <QNetworkAccessManager>
#include <QObject>
#include <QPointer>
#include <QStringList>
#include <QUrl>
#include <QVersionNumber>
#include <QtQml/qqmlregistration.h>

/// Knows whether there is a newer version, asks GitHub for it once a day if the
/// person lets it, and notices when another version was installed meanwhile. It
/// never installs anything.
class Updates : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    /// It may ask by itself.
    Q_PROPERTY(bool wanted MEMBER m_wanted WRITE setWanted NOTIFY changed)
    Q_PROPERTY(QString version READ version CONSTANT)
    /// The newest version, if it is newer than this one.
    Q_PROPERTY(QString newest READ newest NOTIFY changed)
    /// There is one, and the person did not say to skip it.
    Q_PROPERTY(bool offers READ offers NOTIFY changed)
    Q_PROPERTY(bool asking READ isAsking NOTIFY changed)
    /// What went wrong when the person asked, in words.
    Q_PROPERTY(QString problem READ problem NOTIFY changed)
    /// When GitHub answered last. Without a date it never did.
    Q_PROPERTY(QDateTime asked READ asked NOTIFY changed)
    /// The program was replaced since this window began, and by which version, if
    /// it says so.
    Q_PROPERTY(bool replaced READ isReplaced NOTIFY changed)
    Q_PROPERTY(QString installed READ installed NOTIFY changed)
    /// This version runs here for the first time, after another one.
    Q_PROPERTY(bool fresh READ isFresh NOTIFY changed)
    /// The page of the newest version.
    Q_PROPERTY(QUrl page READ page NOTIFY changed)
    Q_PROPERTY(bool hasNotices READ hasNotices CONSTANT)

public:
    explicit Updates(QObject *parent = nullptr);

    bool m_wanted = false;
    void setWanted(bool wanted);
    static QString version();
    QString newest() const;
    bool offers() const { return !newest().isEmpty() && m_newest != m_skipped; }
    bool isAsking() const { return m_asking; }
    QString problem() const { return m_problem; }
    QDateTime asked() const { return m_asked; }
    bool isReplaced() const { return m_replaced; }
    QString installed() const { return m_installed; }
    bool isFresh() const { return m_fresh; }
    QUrl page() const;
    static bool hasNotices() { return !notices().isEmpty(); }

    /// Asks now.
    Q_INVOKABLE void ask();
    /// Says no more of this newest version.
    Q_INVOKABLE void skip();
    /// The person has seen that this version is new, or that another one is there.
    Q_INVOKABLE void seen();
    Q_INVOKABLE void later();
    /// What installs the newest version here. Empty where only the page can help.
    Q_INVOKABLE QString command() const;
    /// Pages for the reading panel: what is new in the newest version, what each
    /// version changed, and the guide.
    Q_INVOKABLE QUrl news() const;
    Q_INVOKABLE QUrl changes() const;
    Q_INVOKABLE QUrl guide() const;
    /// The form for a problem, with what is known of this computer.
    Q_INVOKABLE QUrl form() const;
    /// Opens the licences of everything inside.
    Q_INVOKABLE void openNotices() const;
    /// The program begins again once it has ended.
    Q_INVOKABLE void beginAgain() { again = true; }

    /// Where the newest version is told, and which program this is. Only the
    /// program itself sets them, so that no test asks the real one.
    static inline QUrl place;
    static inline QString program;
    /// Where the system keeps what it knows of its packages.
    static inline QString root = QStringLiteral("/");
    /// How long after the start it asks, and how often it looks around.
    static inline int soon = 15'000;
    static inline int often = 30'000;
    static inline bool again = false;
    /// Remembers whether there was a window here before this one. To be asked
    /// before anything is saved.
    static void prepare();

Q_SIGNALS:
    void changed();

protected:
    void timerEvent(QTimerEvent *event) override;

private:
    /// What a file is known by.
    struct Stamp
    {
        QDateTime at;
        qint64 size = -1;
        bool operator==(const Stamp &) const = default;
    };
    static Stamp stampOf(const QString &file);
    static QString notices();
    void send(bool byPerson);
    void take(int status, const QByteArray &answer, bool byPerson);
    void lookAtProgram();
    void read();
    void save() const;

    static inline bool wasThere = false;
    QNetworkAccessManager m_network;
    QBasicTimer m_timer;
    bool m_asking = false;
    QString m_problem;
    QDateTime m_asked;
    /// When it was tried last, so that a lost network isn't tried all the time.
    QDateTime m_tried;
    QVersionNumber m_newest;
    QVersionNumber m_skipped;
    QVersionNumber m_seen;
    QString m_news;
    /// The names of its files.
    QStringList m_files;
    Stamp m_self;
    Stamp m_other;
    Stamp m_told;
    bool m_replaced = false;
    QString m_installed;
    bool m_fresh = false;
};
