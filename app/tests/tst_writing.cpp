#include <QClipboard>
#include <QGuiApplication>
#include <QImage>
#include <QMimeData>
#include <QTest>

#include "bash.h"

namespace {

constexpr quint32 KeyE = 18;
constexpr quint32 KeyC = 46;
constexpr quint32 KeyV = 47;

/// The box of a session, if it shows.
QQuickItem *box(const Desk &desk, int session = 0)
{
    QQuickItem *panel = desk.panel(session ? session : desk.workspace->focused());
    QQuickItem *found = panel ? Desk::in(panel, "writingBox") : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QQuickItem *part(const Desk &desk, const char *name)
{
    QQuickItem *found = box(desk) ? Desk::in(box(desk), name) : nullptr;
    return found && found->isVisible() ? found : nullptr;
}

QQuickItem *field(const Desk &desk) { return part(desk, "writingText"); }
QString written(const Desk &desk) { return field(desk)->property("text").toString(); }
QString note(const Desk &desk)
{
    return part(desk, "writingNote") ? part(desk, "writingNote")->property("text").toString() : QString();
}
bool maySend(const Desk &desk) { return part(desk, "send") && part(desk, "send")->isEnabled(); }

void newLine(const Desk &desk) { desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r")); }
void send(const Desk &desk) { desk.press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r")); }
void escape(const Desk &desk) { desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b")); }

void writeLines(const Desk &desk, const QString &text)
{
    for (const QChar letter : text) {
        if (letter == u'\n')
            newLine(desk);
        else
            desk.press(0, {}, Qt::Key_unknown, letter);
    }
}

/// Where the text cursor would stand at a place in the text.
QRectF at(const Desk &desk, int position)
{
    QRectF area;
    QMetaObject::invokeMethod(field(desk), "positionToRectangle", Q_RETURN_ARG(QRectF, area), Q_ARG(int, position));
    return area;
}
bool startsRight(const Desk &desk, int position) { return at(desk, position).x() > field(desk)->width() / 2; }
int cursor(const Desk &desk) { return field(desk)->property("cursorPosition").toInt(); }

/// Says what the made-up Claude Code does at so many letters.
void turn(const Home &home, const QByteArray &what)
{
    home.write("home/turn.new", what);
    QVERIFY(QFile::rename(home.path("home/turn.new"), home.path("home/turn")));
}

void runClaude(const Desk &desk)
{
    QVERIFY(ready(desk));
    type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
    const int session = desk.workspace->focused();
    QVERIFY(Desk::shows(desk.viewOf(session), QStringLiteral("a line below")));
    QTRY_VERIFY(desk.panel(session)->property("claude").toBool());
}

void openBox(const Desk &desk)
{
    desk.press(KeyE, Both);
    QVERIFY(box(desk));
    QVERIFY(field(desk)->hasActiveFocus());
}

} // namespace

class WritingTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void aSavedMessageGoesIntoTheBoxAndIsNotSent()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        // While it is closed, it is nowhere in the window.
        const auto isOpen = [&] { return !desk.all("savedRows").isEmpty(); };
        const auto open = [&] {
            desk.click(part(desk, "openSaved"));
            QTRY_VERIFY(isOpen());
        };
        open();
        QVERIFY(desk.item("noMessages")->isVisible());
        desk.press(1, {}, Qt::Key_Escape);
        QTRY_VERIFY(!isOpen());
        QTRY_VERIFY(field(desk)->hasActiveFocus());
        writeLines(desk, QStringLiteral("راجع الملف\nثم اختبره"));
        open();
        desk.click(desk.item("keepForAll"));
        QTRY_COMPARE(desk.all("savedMessage").size(), 1);
        desk.press(1, {}, Qt::Key_Escape);
        QTRY_VERIFY(field(desk)->hasActiveFocus());
        // It comes behind what is written, and stays there.
        QMetaObject::invokeMethod(field(desk), "clear");
        writeLines(desk, QStringLiteral("أولًا"));
        open();
        desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_COMPARE(written(desk), QStringLiteral("أولًا\n\nراجع الملف\nثم اختبره"));
        QTRY_VERIFY(field(desk)->hasActiveFocus());
        // The palette has it, too, as long as Claude is there to read it.
        desk.press(25, Both);
        for (const QChar letter : QStringLiteral("اختبره"))
            desk.press(0, {}, Qt::Key_unknown, letter);
        QTRY_COMPARE(desk.all("found").size(), 1);
        desk.press(111, Qt::ShiftModifier, Qt::Key_Delete);
        QTRY_COMPARE(desk.all("found").size(), 0);
        QVERIFY(desk.workspace->savedTexts(desk.workspace->focused()).isEmpty());
    }

    void itOpensWhereClaudeRuns()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyE, Both);
        QVERIFY(!box(desk));
        QTRY_VERIFY(desk.item("advice")->isVisible());
        QVERIFY(desk.item("adviceText")->property("text").toString().contains(QStringLiteral("Claude Code")));
        desk.click(desk.item("adviceSeen"));
        const int first = desk.workspace->focused();
        runClaude(desk);
        openBox(desk);
        const QQuickItem *panel = desk.panel(first);
        const QRectF area = box(desk)->mapRectToItem(panel, box(desk)->boundingRect());
        QVERIFY(area.bottom() <= panel->height() && area.bottom() > panel->height() - 30);
        QVERIFY(area.left() >= 0 && area.right() <= panel->width());
        // A few rows at the top have no reason to move.
        QTest::qWait(100);
        QCOMPARE(desk.view->y(), 0.0);
        // The same keys close it.
        desk.press(KeyE, Both);
        QVERIFY(!box(desk));
        QVERIFY(desk.view->hasActiveFocus());
        openBox(desk);
        desk.press(KeyD, Both);
        QVERIFY(ready(desk));
        QVERIFY(!box(desk));
        QVERIFY(box(desk, first));
        // Going back finds the keyboard where it was.
        desk.press(KeyTab, Qt::ControlModifier);
        QTRY_COMPARE(desk.workspace->focused(), first);
        QTRY_VERIFY(field(desk)->hasActiveFocus());
        desk.click(desk.view);
        QVERIFY(desk.view->hasActiveFocus());
        desk.press(KeyE, Both);
        QVERIFY(field(desk)->hasActiveFocus());
        desk.click(part(desk, "closeWriting"));
        QVERIFY(!box(desk));
        QVERIFY(desk.view->hasActiveFocus());
    }

    void whatWasSaidLastStaysInSight()
    {
        const Home home;
        prepare(home);
        home.write("home/held", QByteArray("a row\n").repeated(60) + "last");
        const Desk desk;
        runClaude(desk);
        const QStringList rows = textRows(desk.view);
        QCOMPARE(rows.last(), QStringLiteral("a line below"));
        // The rows reach the lower edge, up to a part of one.
        const double height = desk.view->filled() / static_cast<double>(rows.size());
        QVERIFY(desk.view->height() - desk.view->filled() < height);
        openBox(desk);
        const auto gap = [&] {
            return box(desk)->mapRectToItem(desk.view, box(desk)->boundingRect()).top() - desk.view->filled();
        };
        QTRY_VERIFY(gap() >= 0 && gap() < height);
        escape(desk);
        QCOMPARE(desk.view->y(), 0.0);
    }

    void eachParagraphHasItsSide()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const QString text = QStringLiteral("Qt مكتبة رسومية جيدة\nplain English\nرسالة");
        writeLines(desk, text);
        QCOMPARE(written(desk), text);
        const int second = static_cast<int>(text.indexOf(QStringLiteral("plain")));
        const int third = static_cast<int>(text.indexOf(QStringLiteral("رسالة")));
        const auto sides = [&] {
            return QList<bool>{startsRight(desk, 0), startsRight(desk, second), startsRight(desk, third)};
        };
        const QList<bool> wanted{true, false, true};
        QTRY_COMPARE(sides(), wanted);
        // An undo takes back letters, never only a side.
        int steps = 0;
        while (!written(desk).isEmpty()) {
            const QString before = written(desk);
            desk.press(44, Qt::ControlModifier, Qt::Key_Z);
            QVERIFY2(written(desk) != before, qPrintable(before));
            QVERIFY(++steps < 60);
        }
        for (; steps > 0; --steps)
            desk.press(44, Both, Qt::Key_Z);
        QCOMPARE(written(desk), text);
        QTRY_COMPARE(sides(), wanted);
    }

    void arrowsMoveAsSeen()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const QString line = QStringLiteral("افتح server.ts الآن");
        writeLines(desk, line + u'\n' + line);
        desk.press(103, {}, Qt::Key_Up);
        desk.press(102, {}, Qt::Key_Home);
        QCOMPARE(cursor(desk), 0);
        // From the right edge to the left one, always to the left.
        double x = at(desk, cursor(desk)).x();
        for (int step = 1; step < line.size(); ++step) {
            desk.press(105, {}, Qt::Key_Left);
            const double now = field(desk)->property("cursorRectangle").toRectF().x();
            QVERIFY2(now < x, qPrintable(QString::number(step)));
            x = now;
        }
        // On from the end into the next paragraph, and back.
        while (cursor(desk) != line.size() && cursor(desk) <= line.size())
            desk.press(105, {}, Qt::Key_Left);
        desk.press(105, {}, Qt::Key_Left);
        QCOMPARE(cursor(desk), static_cast<int>(line.size()) + 1);
        desk.press(106, {}, Qt::Key_Right);
        QCOMPARE(cursor(desk), static_cast<int>(line.size()));
    }

    void aMessageIsSentAndTheBoxCloses()
    {
        const Home home;
        prepare(home);
        {
            const Desk desk;
            runClaude(desk);
            openBox(desk);
            QVERIFY(!maySend(desk));
            const QString text = QStringLiteral("راجع الملف src/app.ts من فضلك.\n\nثم أخبرني بما وجدت، ولا تغيّر شيئًا.");
            writeLines(desk, text);
            QTRY_VERIFY(maySend(desk));
            // By now the draft is on the disk.
            QTest::qWait(700);
            send(desk);
            QTRY_VERIFY(!box(desk));
            QVERIFY(desk.view->hasActiveFocus());
            QTRY_COMPARE(QString::fromUtf8(home.read("home/entered")), QStringLiteral("idle:") + text + QChar(0));
            openBox(desk);
            QCOMPARE(written(desk), QString());
            desk.workspace->quit();
        }
        // Not even the next start has it.
        const Desk desk;
        QTRY_VERIFY(textRows(desk.view).last() == QStringLiteral("me>"));
        runClaude(desk);
        openBox(desk);
        QCOMPARE(written(desk), QString());
    }

    void codexAndAntigravityGetMessagesToo_data()
    {
        QTest::addColumn<QString>("program");
        QTest::addColumn<QString>("name");
        QTest::addColumn<QString>("picture");
        QTest::newRow("Codex") << QStringLiteral("codex") << QStringLiteral("Codex") << QStringLiteral("[Image #1]");
        QTest::newRow("Antigravity") << QStringLiteral("agy") << QStringLiteral("Antigravity") << QStringLiteral("1 media attached");
    }

    void codexAndAntigravityGetMessagesToo()
    {
        QFETCH(const QString, program);
        QFETCH(const QString, name);
        QFETCH(const QString, picture);
        const Home home;
        prepare(home);
        const QString file = home.path("home/bin/") + program;
        QVERIFY(QFile::copy(QStringLiteral(STAND_IN_CLAUDE), file));
        QFile::setPermissions(file, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, program);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("a line below")));
        QTRY_VERIFY(desk.panel(desk.workspace->focused())->property("talks").toBool());
        // It says to whom.
        openBox(desk);
        QCOMPARE(part(desk, "writingHint")->property("text").toString(), QStringLiteral("Message to %1").arg(name));
        writeLines(desk, QStringLiteral("أصلح الملف\nand then test it"));
        QTRY_VERIFY(maySend(desk));
        send(desk);
        QTRY_VERIFY(!box(desk));
        QTRY_COMPARE(home.read("home/entered"), QByteArray("idle:أصلح الملف\nand then test it") + '\0');
        // A picture goes into the program itself, too.
        QImage red(40, 30, QImage::Format_RGB32);
        red.fill(Qt::red);
        QGuiApplication::clipboard()->setImage(red);
        desk.press(KeyV, Both);
        QVERIFY(Desk::shows(desk.view, picture));
        // What is there already is not sent along.
        openBox(desk);
        writeLines(desk, QStringLiteral("what is this?"));
        QTRY_VERIFY(maySend(desk));
        send(desk);
        QTRY_VERIFY(note(desk).startsWith(name + QStringLiteral("'s box had text already.")));
        // The person empties it, and then it works.
        home.write("home/wipe", "");
        QTRY_COMPARE(note(desk), QString());
        turn(home, "0 busy now");
        QTRY_VERIFY(note(desk).startsWith(name + QStringLiteral(" is still working.")));
        // It is gone.
        desk.view->forceActiveFocus();
        desk.press(32, Qt::ControlModifier, Qt::Key_D, QStringLiteral("\x04"));
        QTRY_VERIFY(!desk.panel(desk.workspace->focused())->property("talks").toBool());
        QTRY_COMPARE(note(desk), name + QStringLiteral(" no longer runs here."));
    }

    void aMessageOnItsWayLeavesTheKeyboardAlone()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        const QString text = QStringLiteral("كلمة ").repeated(80).trimmed();
        // Everything that may cover the session meanwhile.
        for (const auto &[place, item] : {std::pair<quint32, const char *>{25, "wanted"}, {KeyW, "keepOpen"}}) {
            openBox(desk);
            writeLines(desk, text);
            QTRY_VERIFY(maySend(desk));
            send(desk);
            desk.press(place, Both);
            QVERIFY2(desk.item(item)->hasActiveFocus(), item);
            QTRY_VERIFY(!box(desk));
            QVERIFY2(desk.item(item)->hasActiveFocus(), item);
            writeLines(desk, QStringLiteral("find\n"));
            escape(desk);
            QTRY_VERIFY(desk.view->hasActiveFocus());
            QTest::qWait(500);
            QCOMPARE(QString::fromUtf8(home.read("home/entered")), QStringLiteral("idle:") + text + QChar(0));
            QFile::remove(home.path("home/entered"));
        }
        // Handing it over does not take the keyboard away either.
        write(desk, QStringLiteral("نص"));
        openBox(desk);
        writeLines(desk, text);
        QTRY_VERIFY(maySend(desk));
        send(desk);
        desk.press(25, Both);
        QTRY_VERIFY2(note(desk).contains(QStringLiteral("Enter")), qPrintable(note(desk)));
        QVERIFY(desk.item("wanted")->hasActiveFocus());
        QCOMPARE(home.read("home/entered"), QByteArray());
    }

    void aHeldEscapeEndsWithTheBox()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        escape(desk);
        QVERIFY(desk.view->hasActiveFocus());
        for (int again = 0; again < 5; ++again) {
            QKeyEvent held(QEvent::KeyPress, Qt::Key_Escape, {}, 1 + 8, 0, 0, QStringLiteral("\x1b"), true);
            QCoreApplication::sendEvent(desk.window, &held);
        }
        type(desk, QStringLiteral("x"));
        QTRY_COMPARE(home.read("home/entered"), QByteArray("idle:x") + '\0');
    }

    void closingAsksAboutAMessageNotSent()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        const int id = desk.workspace->focused();
        runClaude(desk);
        QTRY_VERIFY(desk.workspace->stops(id).isEmpty());
        openBox(desk);
        writeLines(desk, QStringLiteral("رسالة طويلة"));
        desk.press(KeyW, Both);
        QVERIFY(desk.item("question")->isVisible());
        QVERIFY(desk.item("questionText")->property("text").toString().contains(QStringLiteral("not sent")));
        escape(desk);
        QCOMPARE(written(desk), QStringLiteral("رسالة طويلة"));
        QVERIFY(field(desk)->hasActiveFocus());
        // Without a text there is nothing to ask.
        QVERIFY(QMetaObject::invokeMethod(field(desk), "clear"));
        desk.press(KeyW, Both);
        QVERIFY(!desk.item("question")->isVisible());
        QTRY_VERIFY(!desk.panel(id));
    }

    void everySessionKeepsItsDraft()
    {
        const Home home;
        prepare(home);
        int first = 0;
        {
            const Desk desk;
            first = desk.workspace->focused();
            runClaude(desk);
            openBox(desk);
            writeLines(desk, QStringLiteral("مسودة\nأولى"));
            escape(desk);
            QVERIFY(!box(desk));
            QVERIFY(desk.view->hasActiveFocus());
            openBox(desk);
            QCOMPARE(written(desk), QStringLiteral("مسودة\nأولى"));
            escape(desk);
            desk.press(KeyT, Both);
            runClaude(desk);
            openBox(desk);
            QCOMPARE(written(desk), QString());
            // The window closes in the middle of writing.
            writeLines(desk, QStringLiteral("two"));
            desk.workspace->quit();
        }
        const Desk desk;
        QCOMPARE(desk.workspace->panes()->rows().size(), 2U);
        QTRY_VERIFY(desk.viewOf(desk.workspace->focused())->hasActiveFocus());
        for (const QString &draft : {QStringLiteral("two"), QStringLiteral("مسودة\nأولى")}) {
            const int session = desk.workspace->focused();
            // The conversation of before is offered; a new one does as well.
            QTRY_VERIFY(textRows(desk.viewOf(session)).last() == QStringLiteral("me>"));
            runClaude(desk);
            openBox(desk);
            QCOMPARE(written(desk), draft);
            QVERIFY(startsRight(desk, 0) == (draft != QStringLiteral("two")));
            // What was there from the beginning can't be undone.
            desk.press(44, Qt::ControlModifier, Qt::Key_Z);
            QCOMPARE(written(desk), draft);
            desk.workspace->show(first);
        }
    }

    void withoutRestNothingIsSent()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        writeLines(desk, QStringLiteral("نعم"));
        QTRY_VERIFY(maySend(desk));
        const auto standsStill = [&](const char *status, const QString &reason) {
            turn(home, QByteArray("0 ") + status + " now");
            QTRY_VERIFY2(note(desk).contains(reason), qPrintable(note(desk)));
            QVERIFY(!maySend(desk));
            send(desk);
            QTest::qWait(100);
            QVERIFY(box(desk));
        };
        standsStill("busy", QStringLiteral("still working"));
        QVERIFY(!part(desk, "copyDraft"));
        standsStill("waiting", QStringLiteral("asks"));
        standsStill("strange", QStringLiteral("doesn't say"));
        desk.click(part(desk, "copyDraft"));
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("نعم"));
        turn(home, "0 idle now");
        QTRY_VERIFY(maySend(desk));
        QCOMPARE(home.read("home/entered"), QByteArray());
        desk.click(desk.view);
        desk.press(KeyD, Qt::ControlModifier, Qt::Key_D, QStringLiteral("\x04"));
        QTRY_VERIFY2(note(desk).contains(QStringLiteral("no longer")), qPrintable(note(desk)));
        QVERIFY(part(desk, "copyDraft"));
        QCOMPARE(written(desk), QStringLiteral("نعم"));
    }

    void aQuestionMidwayStopsTheMessage()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const QString text = QStringLiteral("كلمة ").repeated(60).trimmed();
        writeLines(desk, text);
        QTRY_VERIFY(maySend(desk));
        turn(home, "100 waiting now");
        send(desk);
        QTRY_VERIFY2(note(desk).contains(QStringLiteral("stopped")), qPrintable(note(desk)));
        QCOMPARE(written(desk), text);
        QVERIFY(!maySend(desk));
        QTest::qWait(100);
        QCOMPARE(home.read("home/entered"), QByteArray());
        turn(home, "0 idle now");
        QTRY_VERIFY(maySend(desk));
    }

    void theSenderMayStopIt()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        writeLines(desk, QStringLiteral("كلمة ").repeated(100));
        QTRY_VERIFY(maySend(desk));
        send(desk);
        QTRY_VERIFY(note(desk).contains(u'%'));
        // Nothing changes while it goes.
        write(desk, QStringLiteral("x"));
        QVERIFY(!written(desk).contains(u'x'));
        escape(desk);
        QVERIFY(box(desk));
        QVERIFY2(note(desk).contains(QStringLiteral("stopped")), qPrintable(note(desk)));
        QTest::qWait(300);
        QCOMPARE(home.read("home/entered"), QByteArray());
        write(desk, QStringLiteral("x"));
        QVERIFY(written(desk).contains(u'x'));
    }

    void behindOtherTextThePersonSends()
    {
        const Home home;
        prepare(home);
        home.write("home/held", "كان هنا");
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        writeLines(desk, QStringLiteral("السطر الجديد"));
        QTRY_VERIFY(maySend(desk));
        send(desk);
        QTRY_VERIFY2(note(desk).contains(QStringLiteral("Enter")), qPrintable(note(desk)));
        QVERIFY(!maySend(desk));
        // The keyboard is where Enter is needed.
        QTRY_VERIFY(desk.view->hasActiveFocus());
        QCOMPARE(home.read("home/entered"), QByteArray());
        newLine(desk);
        QTRY_COMPARE(home.read("home/entered"), QByteArray("idle:كان هنا\nالسطر الجديد") + '\0');
        // Now it is on its way, so nothing is left to keep.
        turn(home, "0 busy now");
        QTRY_VERIFY(!box(desk));
        openBox(desk);
        QCOMPARE(written(desk), QString());
    }

    void aMessageThatWasNotTakenUpIsKept()
    {
        const Home home;
        prepare(home);
        home.write("home/held", "كان هنا");
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const QString text = QStringLiteral("السطر الجديد");
        writeLines(desk, text);
        QTRY_VERIFY(maySend(desk));
        send(desk);
        QTRY_VERIFY(note(desk).contains(QStringLiteral("Enter")));
        // Claude begins something by itself, and the text still stands there.
        turn(home, "0 busy now");
        QTest::qWait(900);
        QVERIFY(box(desk));
        QCOMPARE(written(desk), text);
        turn(home, "0 idle now");
        QTest::qWait(900);
        QCOMPARE(written(desk), text);
        QVERIFY(!maySend(desk));
        // The person throws it away there and may send it from here again.
        home.write("home/wipe", "");
        QTRY_VERIFY(maySend(desk));
        QCOMPARE(written(desk), text);
        QCOMPARE(home.read("home/entered"), QByteArray());
    }

    void itGrowsToHalfOfThePanel()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const double small = box(desk)->height();
        const double most = desk.panel(desk.workspace->focused())->height() / 2;
        QVERIFY(small < most / 1.5);
        for (int line = 0; line < 30; ++line)
            writeLines(desk, QStringLiteral("سطر\n"));
        QTRY_VERIFY(box(desk)->height() > small);
        QVERIFY(box(desk)->height() <= most + 1);
        const auto seesCursor = [&] {
            const QRectF now = field(desk)->mapRectToItem(box(desk), field(desk)->property("cursorRectangle").toRectF());
            return now.top() >= 0 && now.bottom() <= part(desk, "send")->mapRectToItem(box(desk), QRectF()).top();
        };
        QTRY_VERIFY(seesCursor());
        desk.press(102, Qt::ControlModifier, Qt::Key_Home);
        QCOMPARE(cursor(desk), 0);
        QTRY_VERIFY(seesCursor());
    }

    void theUsualKeysCopyAndPaste()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        writeLines(desk, QStringLiteral("نص"));
        QVERIFY(QMetaObject::invokeMethod(field(desk), "selectAll"));
        desk.press(KeyC, Both);
        QCOMPARE(QGuiApplication::clipboard()->text(), QStringLiteral("نص"));
        QGuiApplication::clipboard()->setText(QStringLiteral("one\nاثنان"));
        desk.press(KeyV, Both);
        QCOMPARE(written(desk), QStringLiteral("one\nاثنان"));
        QTRY_VERIFY(!startsRight(desk, 0));
        QVERIFY(startsRight(desk, 4));
    }

    void picturesGoWithTheMessage()
    {
        const Home home;
        prepare(home);
        const QByteArray entered = "home/entered";
        QImage red(40, 30, QImage::Format_RGB32);
        red.fill(Qt::red);
        const QString file = home.path("home/صورة 1.png");
        QVERIFY(red.save(file));
        const Desk desk;
        const int id = desk.workspace->focused();
        runClaude(desk);
        openBox(desk);
        const auto pictures = [&] { return desk.all("writingPicture"); };
        QVERIFY(!part(desk, "writingPictures"));
        // One from the screen, without a file.
        QGuiApplication::clipboard()->setImage(red);
        desk.press(KeyV, Both);
        QTRY_COMPARE(pictures().size(), 1);
        QVERIFY(field(desk)->hasActiveFocus());
        QTRY_VERIFY(maySend(desk));
        const QString own = QUrl(pictures()[0]->property("modelData").toUrl()).toLocalFile();
        QVERIFY(own.startsWith(home.path("data")));
        QCOMPARE(QImage(own).pixelColor(3, 3), QColor(Qt::red));
        QCOMPARE(QFile::permissions(own) & (QFile::ReadGroup | QFile::ReadOther), QFile::Permissions());
        // A copied file stays where it is.
        auto *copied = new QMimeData;
        copied->setUrls({QUrl::fromLocalFile(file)});
        QGuiApplication::clipboard()->setMimeData(copied);
        desk.press(KeyV, Both);
        QTRY_COMPARE(pictures().size(), 2);
        QGuiApplication::clipboard()->setImage(red);
        desk.press(KeyV, Qt::ControlModifier, Qt::Key_V);
        QTRY_COMPARE(pictures().size(), 3);
        // The cross takes one out.
        QTest::qWait(50);
        desk.click(Desk::in(pictures()[2], "removePicture"));
        QTRY_COMPARE(pictures().size(), 2);
        // They are asked about, and are still there when the box opens again.
        QVERIFY(desk.workspace->hasDraft(id));
        desk.press(KeyE, Both);
        openBox(desk);
        QCOMPARE(pictures().size(), 2);
        writeLines(desk, QStringLiteral("ما هذا؟"));
        send(desk);
        QTRY_VERIFY(!box(desk));
        QTRY_COMPARE(QString::fromUtf8(home.read(entered)), QStringLiteral("idle:[Image #1] [Image #2] ما هذا؟") + QChar(0));
        QCOMPARE(QString::fromUtf8(home.read("home/pictures")), own + u'\n' + file + u'\n');
        openBox(desk);
        QCOMPARE(pictures().size(), 0);
        QVERIFY(!desk.workspace->hasDraft(id));
    }

    void whatIsNoPictureStaysText()
    {
        const Home home;
        prepare(home);
        home.write("home/notes.txt", "words");
        const Desk desk;
        runClaude(desk);
        openBox(desk);
        const QPoint at = Desk::centre(field(desk));
        const auto drop = [&](const QMimeData &data) {
            QDragEnterEvent enter(at, Qt::CopyAction, &data, Qt::LeftButton, {});
            QCoreApplication::sendEvent(desk.window, &enter);
            QDropEvent event(at, Qt::CopyAction, &data, Qt::LeftButton, {});
            QCoreApplication::sendEvent(desk.window, &event);
        };
        QMimeData words;
        words.setUrls({QUrl::fromLocalFile(home.path("home/notes.txt"))});
        drop(words);
        QTRY_COMPARE(written(desk), home.path("home/notes.txt"));
        QVERIFY(!part(desk, "writingPictures"));
        // Cells of a table come with a picture of them.
        auto *cells = new QMimeData;
        cells->setText(QStringLiteral(" a b"));
        cells->setImageData(QImage(4, 4, QImage::Format_RGB32));
        QGuiApplication::clipboard()->setMimeData(cells);
        desk.press(KeyV, Both);
        QTRY_VERIFY(written(desk).endsWith(QStringLiteral(" a b")));
        QVERIFY(!part(desk, "writingPictures"));
        QImage blue(8, 8, QImage::Format_RGB32);
        blue.fill(Qt::blue);
        QVERIFY(blue.save(home.path("home/blue.png")));
        QMimeData picture;
        picture.setUrls({QUrl::fromLocalFile(home.path("home/blue.png"))});
        drop(picture);
        QTRY_VERIFY(part(desk, "writingPictures"));
        // It went away meanwhile. Nothing is sent without it.
        QVERIFY(QFile::remove(home.path("home/blue.png")));
        send(desk);
        QTRY_VERIFY(note(desk).contains(QStringLiteral("no longer there")));
        QTest::qWait(200);
        QVERIFY(home.read("home/entered").isEmpty());
    }

    void aPictureIsPastedIntoClaudeItself()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QImage red(40, 30, QImage::Format_RGB32);
        red.fill(Qt::red);
        QGuiApplication::clipboard()->setImage(red);
        QVERIFY(ready(desk));
        // A command line has no use for it.
        desk.press(KeyV, Both);
        runClaude(desk);
        desk.press(KeyV, Both);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("[Image #1]")));
    }

    void aPictureIsDroppedOnClaudeItself()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        const QPoint at = Desk::centre(desk.view);
        const auto drop = [&](const QMimeData &data) {
            QDragEnterEvent enter(at, Qt::CopyAction, &data, Qt::LeftButton, {});
            QCoreApplication::sendEvent(desk.window, &enter);
            QDragMoveEvent move(at + QPoint(3, 3), Qt::CopyAction, &data, Qt::LeftButton, {});
            QCoreApplication::sendEvent(desk.window, &move);
            if (!move.isAccepted()) {
                QDragLeaveEvent leave;
                QCoreApplication::sendEvent(desk.window, &leave);
                return false;
            }
            QDropEvent event(at, Qt::CopyAction, &data, Qt::LeftButton, {});
            QCoreApplication::sendEvent(desk.window, &event);
            return true;
        };
        QImage red(40, 30, QImage::Format_RGB32);
        red.fill(Qt::red);
        QMimeData bare;
        bare.setImageData(red);
        // A command line has no use for it.
        QVERIFY(!drop(bare));
        runClaude(desk);
        QVERIFY(drop(bare));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("[Image #1]")));
        const QString path = home.path("home/a shot.png");
        QVERIFY(red.save(path));
        QMimeData file;
        file.setUrls({QUrl::fromLocalFile(path)});
        QVERIFY(drop(file));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("[Image #2]")));
        // What is no picture gives its path.
        QMimeData notes;
        notes.setUrls({QUrl::fromLocalFile(QStringLiteral("/tmp/notes.txt"))});
        QVERIFY(drop(notes));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("/tmp/notes.txt")));
    }
};

QTEST_MAIN(WritingTest)
#include "tst_writing.moc"
