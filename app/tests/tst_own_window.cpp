#include <QGuiApplication>
#include <QTest>
#include <QTimer>

#include "bash.h"

// Sessions in windows of their own.

namespace {

void turnOn(const Home &home, bool on)
{
    home.write("config/seaglass/settings.toml", on ? "more_windows = true\n" : "more_windows = false\n");
}

/// The windows of sessions there are now.
QList<QQuickWindow *> others()
{
    QList<QQuickWindow *> found;
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        auto *quick = qobject_cast<QQuickWindow *>(window);
        if (quick && quick->isVisible() && quick->objectName() == QLatin1StringView("ownWindow"))
            found += quick;
    }
    return found;
}

void write(QWindow *window, const QString &line)
{
    for (const QChar letter : line + u'\r') {
        const Qt::Key key = letter == u'\r' ? Qt::Key_Return : Qt::Key_unknown;
        QKeyEvent press(QEvent::KeyPress, key, {}, 8, 0, 0, letter);
        QCoreApplication::sendEvent(window, &press);
        QKeyEvent release(QEvent::KeyRelease, key, {}, 8, 0, 0, letter);
        QCoreApplication::sendEvent(window, &release);
    }
}

} // namespace

class OwnWindowTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void aSessionMovesToItsOwnWindowAndBack()
    {
        const Home home;
        prepare(home);
        turnOn(home, true);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        type(desk, QStringLiteral("echo before"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nbefore\nme>")));
        desk.workspace->act(Workspace::Act::NewSession);
        const int second = desk.workspace->focused();
        QVERIFY(ready(desk));

        desk.workspace->setApart(first, true);
        QTRY_COMPARE(others().size(), 1);
        QQuickWindow *own = others().constFirst();
        QVERIFY(QTest::qWaitForWindowActive(own));
        // It is the same session, with its text, and here is the other one.
        QTRY_COMPARE(desk.view->window(), own);
        QVERIFY(Desk::textOf(desk.view).contains(QStringLiteral("before")));
        QCOMPARE(desk.workspace->shown(), QList<int>{second});
        QVERIFY(!own->title().isEmpty());
        QTRY_VERIFY(desk.view->hasActiveFocus());
        write(own, QStringLiteral("echo here"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nhere\nme>")));

        // Its row leads to it, and changes nothing in the other window.
        desk.window->requestActivate();
        QVERIFY(QTest::qWaitForWindowActive(desk.window));
        desk.click(desk.row(first));
        QVERIFY(QTest::qWaitForWindowActive(own));
        QCOMPARE(desk.workspace->shown(), QList<int>{second});

        // Closing it stops nothing.
        own->close();
        QTRY_VERIFY(others().isEmpty());
        QTRY_COMPARE(desk.view->window(), desk.window);
        QCOMPARE(desk.workspace->shown(), QList<int>{first});
        QVERIFY(Desk::textOf(desk.view).contains(QStringLiteral("here")));
        QTRY_VERIFY(desk.view->width() > 0 && desk.view->isVisible());
    }

    void theLastOneLeavesAnEmptyStage()
    {
        const Home home;
        prepare(home);
        turnOn(home, true);
        const Desk desk;
        QVERIFY(ready(desk));
        const int only = desk.workspace->focused();
        desk.workspace->setApart(only, true);
        QTRY_COMPARE(others().size(), 1);
        QCOMPARE(desk.workspace->focused(), 0);
        // Without the setting, everything is in one window.
        turnOn(home, false);
        QTRY_VERIFY(others().isEmpty());
        QTRY_COMPARE(desk.workspace->focused(), only);
        // It is offered no longer.
        QVERIFY(!desk.workspace->offers(Workspace::Act::OwnWindow));
        turnOn(home, true);
        QTRY_VERIFY(desk.workspace->offers(Workspace::Act::OwnWindow));
    }

    void aClosedSessionTakesItsWindowWithIt()
    {
        const Home home;
        prepare(home);
        turnOn(home, true);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        desk.workspace->act(Workspace::Act::NewSession);
        QVERIFY(ready(desk));
        desk.workspace->setApart(first, true);
        QTRY_COMPARE(others().size(), 1);
        desk.workspace->close(first);
        QTRY_VERIFY(others().isEmpty());
        QVERIFY(desk.workspace->focused() != 0);
    }

    void withoutTheSettingAllComeBack()
    {
        const Home home;
        prepare(home);
        turnOn(home, true);
        const Desk desk;
        QVERIFY(ready(desk));
        threeApart(desk);
        turnOn(home, false);
        QTRY_VERIFY(others().isEmpty());
        QVERIFY(desk.workspace->apart().isEmpty());
    }

    void closingTheMainWindowEndsTheProgram()
    {
        const Home home;
        prepare(home);
        turnOn(home, true);
        const Desk desk;
        QVERIFY(ready(desk));
        threeApart(desk);
        QTimer::singleShot(0, desk.window, [&] { desk.window->close(); });
        QTimer late;
        late.setSingleShot(true);
        connect(&late, &QTimer::timeout, [] { QCoreApplication::exit(7); });
        late.start(3000);
        // As the program itself runs. It must end without the timer.
        QCOMPARE(QCoreApplication::exec(), 0);
        QVERIFY(others().isEmpty());
    }

private:
    static void threeApart(const Desk &desk)
    {
        QList<int> sessions{desk.workspace->focused()};
        for (int more = 0; more < 3; ++more) {
            desk.workspace->act(Workspace::Act::NewSession);
            sessions += desk.workspace->focused();
        }
        for (const int session : sessions.first(3))
            desk.workspace->setApart(session, true);
        QTRY_COMPARE(others().size(), 3);
    }
};

QTEST_MAIN(OwnWindowTest)
#include "tst_own_window.moc"
