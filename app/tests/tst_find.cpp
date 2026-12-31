#include <QClipboard>
#include <QGuiApplication>
#include <QTest>

#include "bash.h"

namespace {

constexpr quint32 KeyF = 33;
constexpr quint32 KeyC = 46;

/// The bar of the session with the keyboard, if it shows.
QQuickItem *bar(const Desk &desk)
{
    QQuickItem *panel = desk.panel(desk.workspace->focused());
    QQuickItem *found = panel ? Desk::in(panel, "findBar") : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QString said(const Desk &desk, const char *name)
{
    const QQuickItem *text = bar(desk) ? Desk::in(bar(desk), name) : nullptr;
    return text && text->isVisible() ? text->property("text").toString() : QString();
}

QQuickItem *field(const Desk &desk)
{
    return bar(desk) ? Desk::in(bar(desk), "findText") : nullptr;
}

void go(const Desk &desk, Qt::KeyboardModifiers modifiers = {})
{
    desk.press(KeyEnter, modifiers, Qt::Key_Return, QStringLiteral("\r"));
}

/// Opens the bar in a session that has printed something, and looks for a text.
void look(const Desk &desk, const QString &text)
{
    desk.press(KeyF, Both);
    QVERIFY(bar(desk));
    QVERIFY(field(desk)->hasActiveFocus());
    write(desk, text);
}

} // namespace

class FindTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void placesAreCountedAndMarked()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo 'ملف أحمد'; seq 200; echo 'أحمد احمد'"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n200\n")));
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("احمد"));
        // The command itself has three.
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("6 of 6"));
        const TerminalView *view = desk.view;
        QTRY_COMPARE(view->foundAreas().size(), 1);
        // The current one is the last, at the left end of its Arabic row.
        QVERIFY(view->currentArea().isValid());
        QTRY_VERIFY(view->currentArea().left() < view->foundAreas().constFirst().left());
        QVERIFY(view->currentArea().left() > view->width() / 2);
        go(desk);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("5 of 6"));
        go(desk);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("4 of 6"));
        // That one stands above 200 rows of numbers.
        QVERIFY(Desk::shows(view, QStringLiteral("\n1\n2\n3")));
        go(desk, Qt::ShiftModifier);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("5 of 6"));
        desk.press(103, {}, Qt::Key_Up);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("4 of 6"));
        desk.press(108, {}, Qt::Key_Down);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("5 of 6"));
        desk.click(Desk::in(bar(desk), "findUp"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("4 of 6"));
        desk.click(Desk::in(bar(desk), "findDown"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("5 of 6"));
        QVERIFY(field(desk)->hasActiveFocus());
        write(desk, QStringLiteral("xyz"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("Not found"));
        QTRY_VERIFY(view->foundAreas().isEmpty());
        QVERIFY(!view->currentArea().isValid());
    }

    void escapeGivesTheKeyboardBack()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo one; echo one"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\none\none\n")));
        look(desk, QStringLiteral("one"));
        QTRY_VERIFY(!desk.view->foundAreas().isEmpty());
        desk.press(1, {}, Qt::Key_Escape);
        QVERIFY(!bar(desk));
        QVERIFY(desk.view->hasActiveFocus());
        QTRY_VERIFY(desk.view->foundAreas().isEmpty());
        // The words are still there, ready to be written over.
        desk.press(KeyF, Both);
        QCOMPARE(field(desk)->property("text").toString(), QStringLiteral("one"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("4 of 4"));
        write(desk, QStringLiteral("e"));
        QCOMPARE(field(desk)->property("text").toString(), QStringLiteral("e"));
        // The usual keys copy in the field, not in the session.
        QVERIFY(QMetaObject::invokeMethod(field(desk), "selectAll"));
        desk.press(KeyC, Both);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("e"));
        desk.click(Desk::in(bar(desk), "findClose"));
        QVERIFY(!bar(desk));
        QVERIFY(desk.view->hasActiveFocus());
        type(desk, QStringLiteral("echo typed"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\ntyped")));
    }

    void itBelongsToOneSession()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        look(desk, QStringLiteral("me"));
        desk.press(KeyD, Both);
        QVERIFY(ready(desk));
        QVERIFY(desk.workspace->focused() != first);
        QVERIFY(!bar(desk));
        // A click into the bar takes the keyboard there and keeps it.
        desk.click(Desk::in(desk.panel(first), "findText"));
        QTRY_COMPARE(desk.workspace->focused(), first);
        QVERIFY(field(desk)->hasActiveFocus());
        write(desk, QStringLiteral(">"));
        const QString text = field(desk)->property("text").toString();
        QVERIFY(text.size() == 3 && text.contains(u'>'));
    }

    void theBarNeverHidesThePlace()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; echo أحمد; seq 9; echo 'three words here'"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nthree words here\n")));
        const auto bars = [&] { return bar(desk)->mapRectToItem(desk.view, bar(desk)->boundingRect()); };
        look(desk, QStringLiteral("أحمد"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("1 of 1"));
        QTRY_VERIFY(desk.view->currentArea().isValid());
        QTRY_VERIFY(!bars().intersects(desk.view->currentArea()));
        QTRY_VERIFY(bars().top() > desk.view->height() / 2);
        // What the terminal says meanwhile stands above it.
        const auto lies = [&](QQuickItem *item) { return item->mapRectToItem(desk.view, item->boundingRect()); };
        QVERIFY(QMetaObject::invokeMethod(desk.item("toast"), "say", Q_ARG(QString, QStringLiteral("Copied")),
                                          Q_ARG(QVariant, 60000), Q_ARG(QVariant, QString())));
        QTRY_VERIFY(desk.item("toast")->isVisible());
        QTRY_VERIFY(lies(desk.item("toast")).bottom() < bars().top());
        desk.workspace->advise(QStringLiteral("Something is to be known."));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        QTRY_VERIFY(lies(desk.item("advice")).bottom() < bars().top());
        QVERIFY(QMetaObject::invokeMethod(field(desk), "selectAll"));
        write(desk, QStringLiteral("three"));
        QTRY_VERIFY(bars().top() < 20);
    }

    void aPatternFindsWhatWordsDoNot()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; echo 'E12 E345 end'"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("E12 E345 end\n")));
        look(desk, QStringLiteral("E\\d+ "));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("Not found"));
        // By keyboard, and the words stay.
        desk.press(15, {}, Qt::Key_Tab);
        QVERIFY(Desk::in(bar(desk), "findPattern")->hasActiveFocus());
        desk.press(57, {}, Qt::Key_Space, QStringLiteral(" "));
        QTRY_VERIFY(said(desk, "findCount").endsWith(QStringLiteral(" of 2")));
        desk.click(field(desk));
        write(desk, QStringLiteral("("));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("No pattern yet"));
    }

    void theOtherSessionsAreLookedThrough()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        type(desk, QStringLiteral("clear; echo needle needle; seq 90"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\n90\n")));
        desk.press(KeyT, Both);
        QVERIFY(ready(desk));
        QVERIFY(desk.workspace->focused() != first);
        look(desk, QStringLiteral("needle"));
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("Not found"));
        QVERIFY(desk.all("findOther").isEmpty());
        desk.click(Desk::in(bar(desk), "findAll"));
        QTRY_COMPARE(desk.all("findOther").size(), 1);
        desk.settle(desk.all("findOther").constFirst());
        QCOMPARE(desk.all("findOther").constFirst()->property("aside").toString(), QStringLiteral("2"));
        for (int step = 0; step < 3; ++step)
            desk.press(15, {}, Qt::Key_Tab);
        QVERIFY(Desk::in(bar(desk), "findOthers")->hasActiveFocus());
        go(desk);
        QCOMPARE(desk.workspace->focused(), first);
        QTRY_COMPARE(said(desk, "findCount"), QStringLiteral("2 of 2"));
        QVERIFY(field(desk)->hasActiveFocus());
        QTRY_COMPARE(said(desk, "findNowhere"), QStringLiteral("In no other session"));
    }

    void claudeSaysWhereOlderMessagesAre()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("hello"));
        QCOMPARE(said(desk, "findOlder"), QString());
        desk.press(1, {}, Qt::Key_Escape);
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        desk.press(KeyF, Both);
        QTRY_COMPARE(said(desk, "findOlder"), QStringLiteral("Search older messages"));
        desk.click(Desk::in(bar(desk), "findOlder"));
        const QQuickItem *palette = desk.item("palette");
        QVERIFY(palette->isVisible());
        QCOMPARE(desk.item("wanted")->property("text").toString(), QStringLiteral("hello"));
        QVERIFY(desk.item("wanted")->hasActiveFocus());
        QVERIFY(!bar(desk));
    }
};

QTEST_MAIN(FindTest)
#include "tst_find.moc"
