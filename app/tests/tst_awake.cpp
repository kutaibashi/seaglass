#include "bash.h"

/// The desktop's guard over sleep, made up.
class Power : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.freedesktop.PowerManagement.Inhibit")

public:
    QHash<uint, QString> held;
    int asked = 0;

public Q_SLOTS:
    Q_SCRIPTABLE uint Inhibit(const QString &, const QString &why)
    {
        held[static_cast<uint>(++asked)] = why;
        return static_cast<uint>(asked);
    }
    Q_SCRIPTABLE void UnInhibit(uint cookie) { held.remove(cookie); }
};

/// Whether the computer may go to sleep by itself.
class AwakeTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QDBusConnection bus = Notifications::bus();
        QVERIFY(bus.registerObject(QStringLiteral("/org/freedesktop/PowerManagement/Inhibit"), &m_power,
                                   QDBusConnection::ExportScriptableSlots));
        QVERIFY(bus.registerService(QStringLiteral("org.freedesktop.PowerManagement")));
    }
    void init()
    {
        m_power.held.clear();
        m_power.asked = 0;
    }

    void itStaysAwakeOnlyWhileClaudeWorks()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        // A command is no reason.
        type(desk, QStringLiteral("sleep 1.5"));
        QTest::qWait(1200);
        QVERIFY(m_power.held.isEmpty());
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE(m_power.held.size(), 1);
        QCOMPARE(m_power.held.values().constFirst(), QStringLiteral("An AI is working"));
        QTest::qWait(1200);
        QCOMPARE(m_power.asked, 1);
        // While it asks something, nothing goes on.
        type(desk, QStringLiteral("waiting"));
        QTRY_VERIFY(m_power.held.isEmpty());
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE(m_power.held.size(), 1);
        type(desk, QStringLiteral("idle"));
        QTRY_VERIFY(m_power.held.isEmpty());
    }

    void itStaysAwakeWhileCodexWorks()
    {
        const Home home;
        prepare(home);
        QVERIFY(QFile::copy(QStringLiteral(STAND_IN_CHAT), home.path("home/bin/codex")));
        QFile::setPermissions(home.path("home/bin/codex"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("codex"));
        QTRY_VERIFY(desk.workspace->talks(desk.workspace->focused()));
        QVERIFY(m_power.held.isEmpty());
        type(desk, QStringLiteral("ask Mend the gate"));
        QTRY_COMPARE(m_power.held.size(), 1);
        QCOMPARE(m_power.held.values().constFirst(), QStringLiteral("An AI is working"));
        type(desk, QStringLiteral("answer It is mended."));
        QTRY_VERIFY(m_power.held.isEmpty());
    }

    void itCanBeTurnedOff()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        type(desk, QStringLiteral("busy"));
        QTRY_COMPARE(m_power.held.size(), 1);
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("stay_awake"), QStringLiteral("false")));
        QTRY_VERIFY(m_power.held.isEmpty());
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("stay_awake"), QStringLiteral("true")));
        QTRY_COMPARE(m_power.held.size(), 1);
    }

private:
    Power m_power;
};

QTEST_MAIN(AwakeTest)
#include "tst_awake.moc"
