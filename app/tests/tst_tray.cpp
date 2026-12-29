#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusInterface>
#include <QDBusMessage>
#include <QDBusReply>
#include <QDBusVariant>
#include <QTest>

#include "desk.h"

/// Keeps the signs of programs, made up.
class Keeper : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kde.StatusNotifierWatcher")

public:
    QStringList signs;

public Q_SLOTS:
    Q_SCRIPTABLE void RegisterStatusNotifierItem(const QString &who) { signs += who; }
};

class TrayTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QVERIFY(m_desktop.begin());
        QVERIFY(bus().registerObject(QStringLiteral("/StatusNotifierWatcher"), &m_keeper,
                                     QDBusConnection::ExportScriptableSlots));
    }

    void theSignSaysWhoWaitsAndLeadsThere()
    {
        const Home home(Asker);
        const Desk desk;
        const int asks = desk.workspace->focused();
        // Both ask, and who asked first is the one that it leads to.
        QTRY_COMPARE(desk.workspace->waitingSession(), asks);
        desk.workspace->act(Workspace::Act::NewSession);
        QTRY_COMPARE(desk.workspace->waitingCount(), 2);
        // Off, there is none.
        QVERIFY(bus().registerService(QStringLiteral("org.kde.StatusNotifierWatcher")));
        QTest::qWait(100);
        QVERIFY(m_keeper.signs.isEmpty());
        turnOn(home, true);
        QTRY_COMPARE(m_keeper.signs.size(), 1);
        const QString who = m_keeper.signs.constFirst();
        QTRY_COMPARE(says(who, "Status"), QStringLiteral("NeedsAttention"));
        QCOMPARE(says(who, "IconName"), QStringLiteral("seaglass"));
        QDBusMessage call = QDBusMessage::createMethodCall(who, QStringLiteral("/StatusNotifierItem"),
                                                           QStringLiteral("org.kde.StatusNotifierItem"),
                                                           QStringLiteral("Activate"));
        call << 0 << 0;
        QCOMPARE(bus().call(call, QDBus::BlockWithGui).type(), QDBusMessage::ReplyMessage);
        QTRY_COMPARE(desk.workspace->focused(), asks);
        // A desktop that begins again hears of it again.
        bus().unregisterService(QStringLiteral("org.kde.StatusNotifierWatcher"));
        QVERIFY(bus().registerService(QStringLiteral("org.kde.StatusNotifierWatcher")));
        QTRY_COMPARE(m_keeper.signs.size(), 2);
        turnOn(home, false);
        QTRY_VERIFY(!bus().interface()->isServiceRegistered(who));
    }

private:
    static QDBusConnection bus() { return Notifications::bus(); }
    static void turnOn(const Home &home, bool on)
    {
        home.write("config/seaglass/settings.toml", on ? "tray = true\n" : "tray = false\n");
    }
    static QString says(const QString &who, const char *name)
    {
        QDBusMessage call = QDBusMessage::createMethodCall(who, QStringLiteral("/StatusNotifierItem"),
                                                           QStringLiteral("org.freedesktop.DBus.Properties"),
                                                           QStringLiteral("Get"));
        call << QStringLiteral("org.kde.StatusNotifierItem") << QString::fromLatin1(name);
        const QDBusReply<QDBusVariant> answer = bus().call(call, QDBus::BlockWithGui);
        return answer.value().variant().toString();
    }

    static constexpr const char *Asker = R"sh(stty raw -echo
printf '\033]7501;state=blocked:app=claude-code\033\\'
exec cat
)sh";
    Notifications m_desktop;
    Keeper m_keeper;
};

QTEST_MAIN(TrayTest)

#include "tst_tray.moc"
