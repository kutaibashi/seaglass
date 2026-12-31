#include <QClipboard>
#include <QGuiApplication>
#include <QTest>

#include "bash.h"

// The advanced features: nothing of them is there until it is turned on.

namespace {

constexpr quint32 KeyY = 21;
constexpr quint32 KeyP = 25;
constexpr quint32 KeyH = 35;
constexpr quint32 KeyA = 30;
constexpr quint32 KeyS = 31;

/// A key that writes nothing.
void key(const Desk &desk, Qt::Key which)
{
    desk.press(0, {}, which, which == Qt::Key_Return ? QStringLiteral("\r") : QString());
}

void turnOn(const Home &home, const QByteArray &setting)
{
    home.write("config/seaglass/settings.toml", setting + " = true\n");
}

} // namespace

class ExtrasTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void theCommandStaysAboveItsOutput()
    {
        const Home home;
        prepare(home);
        turnOn(home, "command_on_top");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo ملف; seq 200"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200\n")));
        QTRY_COMPARE(desk.view->onTop(), QStringLiteral("echo ملف; seq 200"));
        const QQuickItem *line = desk.item("onTop");
        QVERIFY(line->isVisible());
        desk.click(line);
        QTRY_COMPARE(desk.view->rowsAbove(), 0);
        QTRY_VERIFY(!line->isVisible());
    }

    void withoutItNothingIsAbove()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("seq 200"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200\n")));
        QVERIFY(ready(desk));
        QVERIFY(!desk.item("onTop")->isVisible());
    }

    void theOutputIsFoldedAndFiltered()
    {
        const Home home;
        prepare(home);
        turnOn(home, "fold_output");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("seq 200"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200\n")));
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo '  ملف أحمد'; echo last; (exit 2)"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nlast\n")));
        QVERIFY(ready(desk));

        desk.press(KeyY, Both);
        QTRY_COMPARE(desk.all("foldCommand").size(), 2);
        QVERIFY(desk.all("foldLine").isEmpty());
        const auto words = [](const QQuickItem *item, const char *name) { return item->property(name).toString(); };
        QCOMPARE(words(desk.all("foldCommand").constFirst(), "plain"), QStringLiteral("seq 200"));
        QCOMPARE(desk.all("foldCommand").constFirst()->property("many").toInt(), 200);
        QVERIFY(desk.all("foldCommand").constLast()->property("failed").toBool());
        // The last one is chosen, and opens.
        key(desk, Qt::Key_Right);
        QTRY_COMPARE(desk.all("foldLine").size(), 2);
        QCOMPARE(words(desk.all("foldLine").constFirst(), "plain"), QStringLiteral("  ملف أحمد"));
        QVERIFY(desk.all("foldLine").constFirst()->property("fromRight").toBool());
        key(desk, Qt::Key_Left);
        QTRY_COMPARE(desk.all("foldLine").size(), 0);
        // Only what fits, however it is spelled.
        write(desk, QStringLiteral("احمد"));
        QTRY_COMPARE(desk.all("foldLine").size(), 1);
        QVERIFY(QMetaObject::invokeMethod(desk.item("foldWanted"), "selectAll"));
        write(desk, QStringLiteral("nowhere"));
        QTRY_VERIFY(desk.item("foldNothing")->isVisible());
        QVERIFY(QMetaObject::invokeMethod(desk.item("foldWanted"), "selectAll"));
        write(desk, QStringLiteral("17"));
        QTRY_VERIFY(desk.all("foldLine").size() > 3);
        // A line is gone to.
        key(desk, Qt::Key_Down);
        key(desk, Qt::Key_Return);
        QVERIFY(!desk.item("foldedOutput")->isVisible());
        QVERIFY(desk.view->hasActiveFocus());
        QTRY_COMPARE(desk.view->rowsAbove(), 17);
    }

    void lettersTakePathsAndLinks()
    {
        const Home home;
        prepare(home);
        turnOn(home, "hints");
        home.write("home/note.txt", "");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; printf 'https://a.b/c\\nnote.txt\\n'"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("note.txt\n")));
        QVERIFY(ready(desk));
        const auto shows = [&] {
            desk.press(KeyH, Both);
            QTRY_COMPARE(desk.all("hint").size(), 2);
        };
        shows();
        // The nearest to the end has the first letter. The key counts, not
        // what it writes.
        desk.press(KeyA, {}, Qt::Key_unknown, QStringLiteral("ش"));
        QTRY_VERIFY(QGuiApplication::clipboard()->text().endsWith(QStringLiteral("/note.txt")));
        QTRY_COMPARE(desk.all("hint").size(), 0);
        shows();
        desk.press(KeyS, Qt::ShiftModifier, Qt::Key_S, QStringLiteral("S"));
        QTRY_COMPARE(Desktop::instance().opened.size(), 1);
        QCOMPARE(Desktop::instance().opened.constFirst().toString(), QStringLiteral("https://a.b/c"));
        // Anything else puts them away, and the program hears nothing of it.
        shows();
        key(desk, Qt::Key_Escape);
        QTRY_COMPARE(desk.all("hint").size(), 0);
        QCOMPARE(textRows(desk.view).constLast(), QStringLiteral("me>"));
    }

    void aRowHasTheBranchAndTheLastLine()
    {
        const Home home;
        prepare(home);
        home.folder("home/.git");
        home.write("home/.git/HEAD", "ref: refs/heads/menu\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo تمت الترجمة"));
        QQuickItem *row = desk.row(desk.workspace->focused());
        const auto says = [&](const char *name) {
            const QQuickItem *text = desk.in(row, name);
            return text && text->isVisible() ? text->property("text").toString() : QString();
        };
        // Off, nothing of it is there.
        QCOMPARE(says("rowLine"), QString());
        QTRY_COMPARE(says("rowBranch"), QStringLiteral("menu"));
        QCOMPARE(row->height(), 56);
        home.write("config/seaglass/settings.toml", "beginning = \"known\"\nrow_lines = 3\n");
        QTRY_COMPARE(says("rowLine"), QStringLiteral("تمت الترجمة"));
        QCOMPARE(row->height(), 76);
        home.write("config/seaglass/settings.toml", "beginning = \"known\"\nrow_lines = 1\n");
        QTRY_COMPARE(row->height(), 36);
        QCOMPARE(says("rowBranch"), QString());
    }

    void aFixIsOfferedAndNeverRun()
    {
        const Home home;
        prepare(home);
        turnOn(home, "fixes");
        // What the desktop's helper prints when a program is missing.
        home.write("home/told", "Command 'sl' not found, but can be installed with:\nsudo apt install sl\n");
        const Desk desk;
        QVERIFY(ready(desk));
        const auto fails = [&](const QString &line) {
            type(desk, line);
            QTRY_VERIFY(desk.item("fix")->isVisible());
            QVERIFY(ready(desk));
        };
        const auto line = [&] { return desk.item("fixLine")->property("text").toString(); };
        fails(QStringLiteral("cat told; (exit 127)"));
        QCOMPARE(line(), QStringLiteral("sudo apt install sl"));
        QCOMPARE(desk.item("fixTitle")->property("text").toString(), QStringLiteral("It can be installed:"));
        // It hides nothing of the prompt.
        const QQuickItem *fix = desk.item("fix");
        QVERIFY(fix->mapToScene({}).y() >= desk.view->mapToScene({}).y() + desk.view->filled());
        // Enter is for the prompt.
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!fix->isVisible());
        QVERIFY(ready(desk));
        QCOMPARE(textRows(desk.view).constLast(), QStringLiteral("me>"));

        fails(QStringLiteral("echo EADDRINUSE :::3000; (exit 1)"));
        key(desk, Qt::Key_Tab);
        QTRY_COMPARE(textRows(desk.view).constLast(), QStringLiteral("me> ss -ltnp 'sport = :3000'"));
        QVERIFY(!fix->isVisible());
        desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QVERIFY(ready(desk));

        // At the lower edge the text makes room.
        fails(QStringLiteral("seq 200; cat told; (exit 127)"));
        QTRY_VERIFY(fix->mapToScene({}).y() >= desk.view->mapToScene({}).y() + desk.view->filled());
        key(desk, Qt::Key_Escape);
        QTRY_VERIFY(!fix->isVisible());
        QCOMPARE(desk.view->y(), 0);
        // A command that works needs none.
        type(desk, QStringLiteral("cat told"));
        QVERIFY(ready(desk));
        QTest::qWait(200);
        QVERIFY(!fix->isVisible());
    }

    void withoutTheSwitchNoFixIsOffered()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo EADDRINUSE :::3000; (exit 1)"));
        QVERIFY(ready(desk));
        QTest::qWait(300);
        QVERIFY(!desk.item("fix")->isVisible());
    }

    void linesStayShortOnAWidePage()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.window->resize(1900, 700);
        QTRY_COMPARE(desk.window->width(), 1900);
        const auto letters = [&] { return desk.view->width() / desk.view->cellSize().width(); };
        QTRY_VERIFY(letters() > 110);
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("easy_width"), QStringLiteral("true")));
        QTRY_VERIFY(letters() >= 100 && letters() < 102);
        // It stands in the middle, and the wheel turns the text from the empty sides, too.
        const QQuickItem *panel = desk.panel(desk.workspace->focused());
        const double left = desk.view->mapToItem(panel, {0, 0}).x();
        QVERIFY(std::abs(left - (panel->width() - left - desk.view->width())) <= 1);
        type(desk, QStringLiteral("seq 200"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200")));
        QVERIFY(ready(desk));
        const QPoint side = panel->mapToScene({left / 2, 300}).toPoint();
        QWheelEvent wheel(side, desk.window->mapToGlobal(side), {}, {0, 1200}, Qt::NoButton, Qt::NoModifier, Qt::NoScrollPhase, false);
        QCoreApplication::sendEvent(desk.window, &wheel);
        QTRY_VERIFY(textRows(desk.view).last() != QStringLiteral("me>"));
        // Where there is no more room, nothing is taken from it.
        desk.window->resize(900, 700);
        QTRY_VERIFY(desk.view->width() > panel->width() - 50);
    }

    void withoutThemTheKeysGoToTheProgram()
    {
        const Home home;
        const Desk desk;
        desk.press(KeyY, Both);
        desk.press(KeyH, Both);
        QVERIFY(!desk.item("foldedOutput")->isVisible());
        desk.press(KeyP, Both);
        write(desk, QStringLiteral("folded"));
        QVERIFY(desk.all("found").isEmpty());
    }
};

QTEST_MAIN(ExtrasTest)
#include "tst_extras.moc"
