#include <QProcess>
#include <QQmlEngine>
#include <QSignalSpy>
#include <QTest>

#include <algorithm>
#include <atomic>
#include <thread>

#include "bash.h"
#include "lasting.h"

namespace {

bool asks(const Desk &desk)
{
    return QTest::qWaitFor([&] { return desk.item("question")->isVisible(); }, 3000);
}

QString named(const Desk &desk) { return desk.item("question")->property("names").toStringList().join(u' '); }

TerminalView *front(const Desk &desk) { return desk.viewOf(desk.workspace->focused()); }

/// Arabic text as it stands on the screen, letter by letter from the left.
QString seen(QString text)
{
    std::ranges::reverse(text);
    return text;
}

/// The window wants the program to end.
QSignalSpy endings(const Desk &desk) { return QSignalSpy(qmlEngine(desk.window), &QQmlEngine::quit); }

} // namespace

class LastingTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase()
    {
        // Never the real desktop.
        QVERIFY(qEnvironmentVariableIsSet("SEAGLASS_TEST_BUS"));
        QVERIFY(m_desktop.begin());
    }
    void init()
    {
        m_desktop.told.clear();
        m_desktop.takenBack.clear();
    }

    void aCrashEndsNothing()
    {
        const Home home("echo begun >> ../runs; echo قبل الانهيار; while [ ! -e ../killed ]; do sleep 0.05; done\n"
                        "echo بعد الانهيار; touch ../after; exec cat");
        const Lasting lasting;
        QProcess program;
        program.start(QStringLiteral(APP), QStringList());
        QTRY_COMPARE(home.read("runs"), "begun\n");
        QTRY_COMPARE(lasting.sockets().size(), 1);
        program.kill();
        QVERIFY(program.waitForFinished());
        QCOMPARE(program.exitStatus(), QProcess::CrashExit);
        home.write("killed", {});
        QTRY_VERIFY(QFile::exists(home.path("after")));

        const Desk desk;
        QCOMPARE(desk.workspace->shown().size(), 1);
        QVERIFY(desk.shows(desk.view, seen(QStringLiteral("قبل الانهيار")) + u'\n' + seen(QStringLiteral("بعد الانهيار"))));
        type(desk, QStringLiteral("مرحبا"));
        const QString answer = seen(QStringLiteral("مرحبا"));
        QVERIFY(desk.shows(desk.view, answer + u'\n' + answer));
        QCOMPARE(home.read("runs"), "begun\n");
    }

    void closingLeavesTheSessions()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        {
            const Desk desk;
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("clear; x=41"));
            desk.workspace->act(Workspace::Act::NewSession);
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("clear; x=1"));
            QVERIFY(ready(desk));
            // While something works, it would only hide.
            QTRY_VERIFY(!desk.workspace->works());
            QVERIFY(desk.window->close());
            QVERIFY(!desk.window->isVisible());
        }
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo [$((x+1))]"));
        QVERIFY(desk.shows(front(desk), QStringLiteral("[2]")));
        desk.workspace->act(Workspace::Act::Previous);
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo [$((x+1))]"));
        QVERIFY(desk.shows(front(desk), QStringLiteral("[42]")));
        // The way back to a session that is closed does not lead to it any more.
        desk.workspace->close(desk.workspace->focused());
        QCOMPARE(lasting.sockets().size(), 1);
    }

    void itStaysUnseenWhileClaudeWorks()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude-work claude"));
        QVERIFY(desk.shows(desk.view, QStringLiteral("status idle")));
        type(desk, QStringLiteral("busy"));
        QTRY_VERIFY(desk.workspace->works());
        const QSignalSpy ends = endings(desk);
        QVERIFY(!desk.window->close());
        QVERIFY(!desk.window->isVisible());
        QVERIFY(!desk.item("question")->isVisible());
        QTest::qWait(1500);
        QCOMPARE(ends.size(), 0);
        QCOMPARE(m_desktop.told.size(), 0);

        // The reply is finished. As long as the desktop shows that, a click
        // brings the window back.
        type(desk, QStringLiteral("idle"));
        QTRY_COMPARE(m_desktop.told.size(), 1);
        QTRY_VERIFY(!desk.workspace->works());
        QTest::qWait(1500);
        QCOMPARE(ends.size(), 0);
        Q_EMIT m_desktop.ActionInvoked(m_desktop.told.constFirst().id, QStringLiteral("default"));
        QTRY_VERIFY(desk.window->isVisible());
        QTRY_VERIFY(desk.view->hasActiveFocus());
        QCOMPARE(ends.size(), 0);

        type(desk, QStringLiteral("busy"));
        QTRY_VERIFY(desk.workspace->works());
        QVERIFY(!desk.window->close());
        type(desk, QStringLiteral("idle"));
        QTRY_COMPARE(m_desktop.told.size(), 2);
        Q_EMIT m_desktop.NotificationClosed(m_desktop.told.constLast().id, 1);
        QTRY_COMPARE(ends.size(), 1);
        QVERIFY(!desk.window->isVisible());
        QCOMPARE(lasting.sockets().size(), 1);
    }

    void anotherStartBringsTheWindowBack()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("sleep 50"));
        QTRY_VERIFY(desk.workspace->works());
        const QSignalSpy ends = endings(desk);
        QVERIFY(!desk.window->close());
        QVERIFY(!desk.window->isVisible());
        QMetaObject::invokeMethod(desk.window, "uncover");
        QVERIFY(desk.window->isVisible());
        desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QTRY_VERIFY(!desk.workspace->works());
        QTest::qWait(1500);
        QCOMPARE(ends.size(), 0);
    }

    void stoppingEverythingAsks()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        {
            const Desk desk;
            QVERIFY(ready(desk));
            type(desk, QStringLiteral("x=41; sleep 50"));
            QTRY_VERIFY(desk.workspace->works());
            QMetaObject::invokeMethod(desk.window, "perform", static_cast<int>(Workspace::Act::StopAll));
            QVERIFY(asks(desk));
            QVERIFY(named(desk).contains(QStringLiteral("sleep 50")));
            desk.press(1, {}, Qt::Key_Escape);
            QVERIFY(desk.window->isVisible());
            QMetaObject::invokeMethod(desk.window, "perform", static_cast<int>(Workspace::Act::StopAll));
            QVERIFY(asks(desk));
            desk.click(desk.item("sure"));
            QTRY_VERIFY(!desk.window->isVisible());
            QCOMPARE(lasting.sockets().size(), 0);
        }
        const Desk desk;
        QTRY_COMPARE(desk.view->offer(), TerminalView::Offer::Command);
        QVERIFY(!desk.workspace->works());
    }

    void theSettingTurnsItOff()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("sleep 50"));
        QTRY_VERIFY(desk.workspace->works());
        QVERIFY(desk.workspace->keepRunning());
        QMetaObject::invokeMethod(desk.window, "perform", static_cast<int>(Workspace::Act::Settings));
        QQuickItem *control = desk.item("keepRunning");
        desk.toSetting("keepRunning");
        QTRY_VERIFY(control->isVisible());
        control->forceActiveFocus();
        desk.click(control);
        QTRY_VERIFY(!desk.workspace->keepRunning());
        QVERIFY(!desk.window->close());
        QVERIFY(asks(desk));
        QVERIFY(named(desk).contains(QStringLiteral("sleep 50")));
        desk.click(desk.item("sure"));
        QTRY_VERIFY(!desk.window->isVisible());
        QCOMPARE(lasting.sockets().size(), 0);
    }

    void anotherVersionIsLeftAlone()
    {
        const Home home;
        prepare(home);
        const Lasting lasting;
        {
            const Desk desk;
            QVERIFY(ready(desk));
            QVERIFY(desk.window->close());
        }
        const QStringList sockets = lasting.sockets();
        QCOMPARE(sockets.size(), 1);
        lasting.endAll();

        // In its place, one that speaks another language.
        const int door = ::socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0);
        const sockaddr_un place = Lasting::address(sockets.constFirst());
        QCOMPARE(::bind(door, reinterpret_cast<const sockaddr *>(&place), sizeof place), 0);
        QCOMPARE(::listen(door, 4), 0);
        std::atomic<bool> ended = false;
        std::thread other([&] {
            while (!ended) {
                const int window = ::accept(door, nullptr, nullptr);
                constexpr char Hello[] = {'T', 1, 4, 0, 0, 0, 99, 0, 0, 0};
                char asked = 0;
                if (::read(window, &asked, 1) == 1 && asked == 4) {
                    ended = true;
                    ::unlink(place.sun_path);
                } else {
                    ::send(window, Hello, sizeof Hello, MSG_NOSIGNAL);
                }
                ::close(window);
            }
            ::close(door);
        });
        {
            const Desk desk;
            QTRY_VERIFY(front(desk)->ending().contains(QStringLiteral("another version")));
            QVERIFY(!ended);
            // Whoever wants it anew ends it there.
            desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
            QTRY_VERIFY(ended);
            QVERIFY(ready(desk));
        }
        other.join();
    }

private:
    Notifications m_desktop;
};

QTEST_MAIN(LastingTest)
#include "tst_lasting.moc"
