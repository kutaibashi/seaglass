#include <QGuiApplication>
#include <QProcess>
#include <QSignalSpy>
#include <QTest>

#include "bash.h"
#include "inside.h"
#include "interface.h"
#include "one_window.h"

// What a program in a session can ask for with the program's own name.

namespace {

QByteArray switchedOn() { return "sessions_from_inside = true\n"; }

/// The window, as the program itself sets it up.
struct Window
{
    Desk desk;
    OneWindow one{QDBusConnection::sessionBus()};
    Inside inside{QDBusConnection::sessionBus()};
    Window()
    {
        one.claim();
        inside.setWorkspace(desk.workspace);
    }
    /// Runs it in the session before the person, and returns how it ended.
    QString ask(const Home &home, const QString &words) const
    {
        QFile::remove(home.path("home/ended"));
        type(desk, QStringLiteral("'" APP "' %1 2> said; echo $? > ended").arg(words));
        const bool ended = QTest::qWaitFor([&] { return home.read("home/ended").endsWith('\n'); }, 10000);
        return ended ? QString::fromUtf8(home.read("home/ended")).trimmed() : QStringLiteral("no answer");
    }
};

} // namespace

class InsideTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase() { prepareInterface(*qGuiApp, QLocale(QLocale::English)); }

    void aSessionOpensBehindAndItsCommandWaits()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", switchedOn());
        home.folder("home/موقعي");
        const Window window;
        const Desk &desk = window.desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        QCOMPARE(window.ask(home, QStringLiteral("--open موقعي --put 'touch ran'")), QStringLiteral("0"));
        QTRY_COMPARE(desk.workspace->panes()->rowCount(), 2);
        // The person stays where they are.
        QCOMPARE(desk.workspace->focused(), first);
        QCOMPARE(desk.workspace->shown(), QList<int>{first});
        const int second = desk.workspace->panes()->rows()[1].id;
        QCOMPARE(desk.workspace->panes()->rows()[1].folder, home.path("home/موقعي"));
        desk.workspace->show(second);
        QTRY_COMPARE(textRows(desk.viewOf(second)).constLast(), QStringLiteral("me> touch ran"));
        QTest::qWait(200);
        QVERIFY(!QFile::exists(home.path("home/موقعي/ran")));
    }

    void aPageIsShownWithoutTakingTheKeyboard()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", switchedOn());
        home.write("home/plan.md", "# Our plan\n");
        home.write("home/other.txt", "words\n");
        const Window window;
        const Desk &desk = window.desk;
        QVERIFY(ready(desk));
        QCOMPARE(window.ask(home, QStringLiteral("--show other.txt")), QStringLiteral("1"));
        QVERIFY(!desk.item("reading")->isVisible());
        QCOMPARE(window.ask(home, QStringLiteral("--show plan.md")), QStringLiteral("0"));
        QTRY_VERIFY(desk.item("reading")->isVisible());
        QVERIFY(desk.view->hasActiveFocus());
    }

    void whatThePersonReadsIsNotTakenAway()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", switchedOn());
        home.write("home/plan.md", "# Our plan\n");
        home.write("home/other.md", "# Another\n");
        const Window window;
        const Desk &desk = window.desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("(until [ -e go ]; do sleep 0.05; done; '" APP "' --show other.md; echo $? > late) &"));
        desk.workspace->show(first);
        QVERIFY(ready(desk));
        QCOMPARE(window.ask(home, QStringLiteral("--show plan.md")), QStringLiteral("0"));
        QTRY_VERIFY(desk.item("reading")->isVisible());
        // Its own session may show the next one.
        QCOMPARE(window.ask(home, QStringLiteral("--show plan.md")), QStringLiteral("0"));
        QVERIFY(desk.workspace->notices().isEmpty());
        home.write("home/go", "");
        QTRY_COMPARE_WITH_TIMEOUT(home.read("home/late"), QByteArray("0\n"), 10000);
        QTRY_COMPARE(desk.workspace->notices().size(), 1);
        QVERIFY(desk.workspace->notices().constFirst().contains(QStringLiteral("other.md")));
        QVERIFY(desk.item("reading")->isVisible());
    }

    void wordsReachThePerson()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", switchedOn());
        const Window window;
        const Desk &desk = window.desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        QSignalSpy alerted(desk.workspace, &Workspace::alerted);
        QCOMPARE(window.ask(home, QStringLiteral("--say 'The build is done'")), QStringLiteral("0"));
        QTRY_VERIFY(!desk.in(desk.panel(first), "toast")->property("visible").isNull());
        QTRY_VERIFY(desk.in(desk.panel(first), "toast")->isVisible());
        QVERIFY(desk.in(desk.panel(first), "toastText")->property("text").toString().contains(QStringLiteral("The build is done")));
        QCOMPARE(alerted.size(), 0);
        // Not again at once.
        QCOMPARE(window.ask(home, QStringLiteral("--say again")), QStringLiteral("1"));
        QVERIFY(home.read("home/said").contains("too often"));
    }

    void nobodyElseIsHeard()
    {
        const Home home;
        prepare(home);
        const Window window;
        const Desk &desk = window.desk;
        QVERIFY(ready(desk));
        // It is off until the person wants it.
        QCOMPARE(window.ask(home, QStringLiteral("--say hello")), QStringLiteral("1"));
        QVERIFY(home.read("home/said").contains("settings"));
        home.write("config/seaglass/settings.toml", switchedOn());
        QTRY_VERIFY(desk.workspace->extras().contains(QStringLiteral("sessions_from_inside")));
        // This test is no program in a session.
        QProcess outside;
        outside.start(QStringLiteral(APP), {QStringLiteral("--open"), QStringLiteral("/")});
        QTRY_COMPARE(outside.state(), QProcess::NotRunning);
        QCOMPARE(outside.exitCode(), 1);
        QVERIFY(outside.readAllStandardError().contains("session"));
        QCOMPARE(desk.workspace->panes()->rowCount(), 1);
        QCOMPARE(window.ask(home, QStringLiteral("--open /no/such/folder")), QStringLiteral("2"));
    }
};

QTEST_MAIN(InsideTest)
#include "tst_inside.moc"
