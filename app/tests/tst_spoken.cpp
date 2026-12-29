#include <QAccessible>
#include <QTest>

#include "bash.h"
#include "spoken.h"

// What a screen reader learns of a session.

namespace {

/// Follows what is told, as a reader does that never looks at the whole text.
struct Listener
{
    QString text;
    QStringList added;
    int cursor = -1;
    int told = 0;
    bool wrong = false;
} listener;

void listen(QAccessibleEvent *event)
{
    if (!qobject_cast<TerminalView *>(event->object()))
        return;
    const auto put = [](int at, const QString &text) {
        listener.wrong |= at < 0 || at > listener.text.size();
        listener.text.insert(at, text);
        listener.added += text;
    };
    const auto cut = [](int at, const QString &text) {
        listener.wrong |= listener.text.mid(at, text.size()) != text;
        listener.text.remove(at, text.size());
    };
    ++listener.told;
    if (event->type() == QAccessible::TextInserted) {
        const auto *news = static_cast<QAccessibleTextInsertEvent *>(event);
        put(news->changePosition(), news->textInserted());
    } else if (event->type() == QAccessible::TextRemoved) {
        const auto *news = static_cast<QAccessibleTextRemoveEvent *>(event);
        cut(news->changePosition(), news->textRemoved());
    } else if (event->type() == QAccessible::TextCaretMoved) {
        listener.cursor = static_cast<QAccessibleTextCursorEvent *>(event)->cursorPosition();
    }
}

QAccessibleTextInterface *text(const Desk &desk)
{
    QAccessibleInterface *about = QAccessible::queryAccessibleInterface(desk.view);
    return about ? about->textInterface() : nullptr;
}

QString all(const Desk &desk) { return text(desk)->text(0, text(desk)->characterCount()); }

/// Whoever begins to listen reads the whole text once.
void beginToListen(const Desk &desk)
{
    listener = {};
    QAccessible::installUpdateHandler(listen);
    QAccessible::setActive(true);
    desk.view->setFocus(false);
    desk.view->forceActiveFocus();
    listener = {.text = all(desk), .added = {}};
}

} // namespace

class SpokenTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void cleanup()
    {
        QAccessible::setActive(false);
        QAccessible::installUpdateHandler(nullptr);
    }

    void aSessionIsReadInReadingOrder()
    {
        const Home home;
        prepare(home);
        home.write("home/words", "افتح الملف (server.ts) الآن\nplain words\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; cat words"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("plain words")));
        QVERIFY(ready(desk));
        QAccessibleInterface *about = QAccessible::queryAccessibleInterface(desk.view);
        QVERIFY(about);
        QCOMPARE(about->role(), QAccessible::Terminal);
        QVERIFY(!about->text(QAccessible::Name).isEmpty());
        QVERIFY(about->state().focused);
        QTRY_COMPARE(all(desk), QStringLiteral("افتح الملف (server.ts) الآن\nplain words\nme> "));
        QCOMPARE(text(desk)->cursorPosition(), static_cast<int>(all(desk).size()));
        // It is found from above, too.
        QAccessibleInterface *above = about->parent();
        QVERIFY(above);
        QVERIFY(above->indexOfChild(about) >= 0);
    }

    void onlyWhatIsNewIsTold()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        beginToListen(desk);
        type(desk, QStringLiteral("echo 'مرحبا بك'"));
        QTRY_COMPARE(listener.text, QStringLiteral("me> echo 'مرحبا بك'\nمرحبا بك\nme> "));
        QTRY_COMPARE(listener.cursor, static_cast<int>(listener.text.size()));
        QVERIFY(!listener.wrong);
        QCOMPARE(listener.added.join(QString()).count(QStringLiteral("me> ")), 1);
        // More than fits, so that all of it moves up.
        type(desk, QStringLiteral("seq 1000 1200"));
        QTRY_VERIFY(listener.text.endsWith(QStringLiteral("1199\n1200\nme> ")));
        QCOMPARE(listener.text, all(desk));
        // One line in the middle changes, and the others are left alone.
        QTest::qWait(200);
        listener.added.clear();
        type(desk, QStringLiteral("printf '\\e[3;1Hnew\\e[K\\e[5;1H'; read"));
        QTRY_VERIFY(listener.added.join(QString()).contains(QStringLiteral("new")));
        QTRY_COMPARE(listener.text, all(desk));
        QVERIFY(!listener.wrong);
        QVERIFY(listener.added.join(QString()).size() < 80);
    }

    void withoutAReaderNothingIsTold()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QAccessible::installUpdateHandler(listen);
        QAccessible::setActive(false);
        listener = {};
        type(desk, QStringLiteral("echo hello"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nhello")));
        QTest::qWait(200);
        QCOMPARE(listener.told, 0);
    }

    void linesAndHiddenLettersAreNotRead()
    {
        const Home home;
        prepare(home);
        home.write("home/box", "│ in a box │\n\x1b[8msecret\x1b[0m word\nالرمز \x1b[8mسري\x1b[0m هنا\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; cat box"));
        QTRY_COMPARE(all(desk), QStringLiteral("  in a box\n       word\nالرمز     هنا\nme> "));
    }

    void aPlaceOnTheScreenHasItsLetter()
    {
        const Home home;
        prepare(home);
        home.write("home/words", "افتح server.ts الآن\n");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("clear; cat words"));
        QTRY_VERIFY(all(desk).startsWith(QStringLiteral("افتح server.ts الآن\n")));
        QTRY_VERIFY(ready(desk));
        const auto *words = text(desk);
        const QRect first = words->characterRect(0);
        const QRect last = words->characterRect(18);
        // An Arabic line begins on the right.
        QVERIFY(first.isValid() && last.isValid() && first.left() > last.right());
        for (const int at : {0, 2, 6, 10, 12, 18})
            QCOMPARE(words->offsetAtPoint(words->characterRect(at).center()), at);
    }

    void changesAreSmall_data()
    {
        QTest::addColumn<QString>("before");
        QTest::addColumn<QString>("after");
        QTest::addColumn<QString>("added");
        QTest::newRow("a letter") << "a\nb" << "a\nbc" << "c";
        QTest::newRow("a line below") << "a\nb" << "a\nb\nc" << "\nc";
        QTest::newRow("moved up") << "a\nb\nc" << "b\nc\nd" << "\nd";
        QTest::newRow("moved up while typing") << "a\nb\nc" << "b\ncc\nd" << "c\nd";
        QTest::newRow("two lines of many") << "a\nb1\nc\nd1\ne" << "a\nb2\nc\nd2\ne" << "22";
        // As Claude Code does it: its box stays, and above it the text goes on.
        QTest::newRow("above a box") << "a\nb\n* 1s\n---\n> \n---" << "b\nc\n* 2s\n---\n> \n---" << "c\n* 2";
        QTest::newRow("an empty last line") << "a\nb1\n" << "a\nb2\n" << "2";
        QTest::newRow("a line taken away") << "a\nb\nc" << "a\nc" << "";
        QTest::newRow("the last lines taken away") << "a\nb\nc" << "a" << "";
        QTest::newRow("from nothing") << "" << "a\nb" << "a\nb";
        QTest::newRow("all else") << "a\nb" << "x\ny\nz" << "x\ny\nz";
        QTest::newRow("cleared") << "a\nb\nme> " << "me> " << "";
        QTest::newRow("nothing") << "a\nb" << "a\nb" << "";
    }
    void changesAreSmall()
    {
        QFETCH(QString, before);
        QFETCH(QString, after);
        QFETCH(QString, added);
        QString text = before;
        QString put;
        for (const Spoken::Change &change : Spoken::changes(before, after)) {
            QCOMPARE(text.mid(change.at, change.removed.size()), change.removed);
            text.replace(change.at, change.removed.size(), change.added);
            put += change.added;
        }
        QCOMPARE(text, after);
        QCOMPARE(put, added);
    }
};

QTEST_MAIN(SpokenTest)
#include "tst_spoken.moc"
