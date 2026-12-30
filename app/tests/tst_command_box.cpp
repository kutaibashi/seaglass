#include <QClipboard>
#include <QGuiApplication>
#include <QStandardPaths>
#include <QTest>

#include "bash.h"

// The box for commands: it is there while Bash waits, and away for all else.

namespace {

constexpr quint32 KeyC = 46;
constexpr Qt::KeyboardModifiers Ctrl = Qt::ControlModifier;

void turnOn(const Home &home)
{
    home.write("config/seaglass/settings.toml", "command_box = true\n");
}

/// A key that writes nothing.
void key(const Desk &desk, Qt::Key which, Qt::KeyboardModifiers modifiers = {})
{
    desk.press(which == Qt::Key_Return ? KeyEnter : 0, modifiers, which,
               which == Qt::Key_Return ? QStringLiteral("\r") : QString());
}

QString written(const Desk &desk) { return desk.item("commandText")->property("text").toString(); }

/// It waits for a command, with the keyboard.
bool waits(const Desk &desk)
{
    return QTest::qWaitFor([&] {
        const QQuickItem *text = desk.item("commandText");
        return text && text->isVisible() && text->hasActiveFocus();
    }, 5000);
}

/// The keyboard is Bash's, or that of a program.
bool stepsAside(const Desk &desk)
{
    return QTest::qWaitFor([&] { return desk.view->hasActiveFocus() && !desk.item("commandBox")->isVisible(); }, 5000);
}

QStringList guesses(const Desk &desk)
{
    QStringList lines;
    for (const QQuickItem *guess : desk.all("commandGuess"))
        lines += guess->property("line").toString();
    lines.sort();
    return lines;
}

} // namespace

class CommandBoxTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void aCommandIsWrittenThereAndRuns()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(waits(desk));
        write(desk, QStringLiteral("echo one"));
        key(desk, Qt::Key_Return, Qt::ShiftModifier);
        write(desk, QStringLiteral("echo two"));
        QCOMPARE(written(desk), QStringLiteral("echo one\necho two"));
        key(desk, Qt::Key_Return);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\none\ntwo\n")));
        QVERIFY(waits(desk));
        QCOMPARE(written(desk), QString());
        // What was written last ends above it.
        const auto *box = desk.item("commandBox");
        QVERIFY(desk.view->mapToScene({0, desk.view->property("filled").toReal()}).y() <= box->mapToScene({}).y());
    }

    void whatCannotBeUndoneWaitsHereToo()
    {
        const Home home;
        prepare(home);
        home.write("config/seaglass/settings.toml", "command_box = true\ncareful = true\n");
        home.write("home/notes.txt", "words");
        const Desk desk;
        QVERIFY(waits(desk));
        const QQuickItem *notice = desk.item("notice");
        write(desk, QStringLiteral("rm notes.txt"));
        key(desk, Qt::Key_Return);
        QTRY_VERIFY(notice->isVisible());
        QVERIFY(desk.view->askTitle().contains(QStringLiteral("notes.txt")));
        // Enter pressed twice loses nothing, and the words are still there.
        key(desk, Qt::Key_Return);
        QTRY_VERIFY(!notice->isVisible());
        QVERIFY(waits(desk));
        QCOMPARE(written(desk), QStringLiteral("rm notes.txt"));
        QVERIFY(QFile::exists(home.path("home/notes.txt")));
        if (!QStandardPaths::findExecutable(QStringLiteral("gio")).isEmpty()) {
            key(desk, Qt::Key_Return);
            QTRY_VERIFY(notice->isVisible());
            desk.click(desk.item("safe"));
            QVERIFY(waits(desk));
            // It stands there, and nothing has run.
            QCOMPARE(written(desk), QStringLiteral("gio trash -- notes.txt"));
            QVERIFY(QFile::exists(home.path("home/notes.txt")));
            desk.press(KeyC, Ctrl, Qt::Key_C, QStringLiteral("\x03"));
            write(desk, QStringLiteral("rm notes.txt"));
        }
        key(desk, Qt::Key_Return);
        QTRY_VERIFY(notice->isVisible());
        // A question about other words than those that stand there now is gone.
        desk.click(desk.item("commandText"));
        key(desk, Qt::Key_End);
        write(desk, QStringLiteral(" other.txt"));
        QTRY_VERIFY(!notice->isVisible());
        QCOMPARE(written(desk), QStringLiteral("rm notes.txt other.txt"));
        QVERIFY(QFile::exists(home.path("home/notes.txt")));
        key(desk, Qt::Key_Return);
        QTRY_VERIFY(notice->isVisible());
        desk.click(desk.item("yes"));
        QTRY_VERIFY(!QFile::exists(home.path("home/notes.txt")));
        QVERIFY(waits(desk));
        QCOMPARE(written(desk), QString());
        // What is harmless runs at once.
        write(desk, QStringLiteral("echo fine"));
        key(desk, Qt::Key_Return);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nfine")));
    }

    void aProgramHasTheSessionForItself()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(waits(desk));
        write(desk, QStringLiteral("cat"));
        key(desk, Qt::Key_Return);
        QVERIFY(stepsAside(desk));
        type(desk, QStringLiteral("said to it"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("said to it\nsaid to it\n")));
        desk.press(KeyD, Ctrl, Qt::Key_D, QStringLiteral("\x04"));
        QVERIFY(waits(desk));
    }

    void whatRanAndWhatIsThereIsSuggested()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        home.write("home/note one.txt", "words of it");
        const Desk desk;
        QVERIFY(waits(desk));
        write(desk, QStringLiteral("echo first"));
        key(desk, Qt::Key_Return);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nfirst\n")));
        QVERIFY(waits(desk));
        QVERIFY(guesses(desk).isEmpty());
        write(desk, QStringLiteral("ec"));
        QTRY_COMPARE(guesses(desk), QStringList{QStringLiteral("echo first")});
        key(desk, Qt::Key_Up);
        QCOMPARE(written(desk), QStringLiteral("echo first"));
        // Back to what was typed.
        key(desk, Qt::Key_Down);
        QCOMPARE(written(desk), QStringLiteral("ec"));
        desk.press(KeyC, Ctrl, Qt::Key_C, QStringLiteral("\x03"));
        QCOMPARE(written(desk), QString());
        write(desk, QStringLiteral("cat no"));
        QTRY_COMPARE(guesses(desk), QStringList{QStringLiteral("cat note\\ one.txt")});
        key(desk, Qt::Key_Tab);
        QCOMPARE(written(desk), QStringLiteral("cat note\\ one.txt"));
        key(desk, Qt::Key_Return);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("words of it")));
        // Without a letter, the arrow brings what ran last.
        QVERIFY(waits(desk));
        key(desk, Qt::Key_Up);
        QTRY_COMPARE(written(desk), QStringLiteral("cat note\\ one.txt"));
    }

    void escGoesOnInBash()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(waits(desk));
        write(desk, QStringLiteral("echo ha"));
        key(desk, Qt::Key_Escape);
        QVERIFY(stepsAside(desk));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("me> echo ha")));
        type(desk, QStringLiteral("lf"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nhalf\n")));
        QVERIFY(waits(desk));
        QCOMPARE(written(desk), QString());
        // An empty line is one for Bash, too, and it stays.
        key(desk, Qt::Key_Return);
        QVERIFY(Desk::shows(desk.view, QStringLiteral("me>\nme>")));
        QVERIFY(waits(desk));
        const int session = desk.workspace->focused();
        desk.press(KeyD, Ctrl, Qt::Key_D, QStringLiteral("\x04"));
        QTRY_VERIFY(!desk.workspace->shown().contains(session));
    }

    void whatWasTypedAheadStaysInBash()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(waits(desk));
        write(desk, QStringLiteral("sleep 0.5"));
        key(desk, Qt::Key_Return);
        QVERIFY(stepsAside(desk));
        write(desk, QStringLiteral("echo"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("me> echo")));
        QTest::qWait(300);
        QVERIFY(stepsAside(desk));
        type(desk, QStringLiteral(" more"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("\nmore\n")));
        QVERIFY(waits(desk));
    }

    void hiddenSignsAreShownFirst()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QVERIFY(waits(desk));
        QGuiApplication::clipboard()->setText(QStringLiteral("touch bad\u202e"));
        desk.press(47, Ctrl, Qt::Key_V, QStringLiteral("\x16"));
        QCOMPARE(written(desk), QStringLiteral("touch bad\u202e"));
        key(desk, Qt::Key_Return);
        QTRY_COMPARE(desk.view->ask(), TerminalView::Ask::HiddenInPaste);
        QTest::qWait(200);
        QVERIFY(!QFile::exists(home.path("home/bad\u202e")));
    }

    void aNoticeDoesNotCoverIt()
    {
        const Home home;
        prepare(home);
        turnOn(home);
        const Desk desk;
        QTRY_VERIFY(desk.item("commandText") && desk.item("commandText")->isVisible());
        desk.workspace->advise(QStringLiteral("Something happened."));
        const QQuickItem *notice = desk.item("advice");
        QTRY_VERIFY(notice->isVisible());
        const QQuickItem *field = desk.item("commandText");
        QTRY_VERIFY(notice->mapToScene(QPointF(0, notice->height())).y() <= field->mapToScene(QPointF()).y());
    }

    void withoutTheSettingThereIsNone()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        QVERIFY(!desk.item("commandBox")->isVisible());
    }
};

QTEST_MAIN(CommandBoxTest)
#include "tst_command_box.moc"
