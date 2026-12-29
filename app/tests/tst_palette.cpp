#include <QGuiApplication>
#include <QTest>

#include "bash.h"
#include "interface.h"

namespace {

constexpr quint32 KeyP = 25;

QString textOf(QQuickItem *row, const char *name)
{
    const QQuickItem *found = Desk::in(row, name);
    return found && found->isVisible() ? found->property("text").toString() : QString();
}

/// The words of a row, as a person reads them.
QString plain(QQuickItem *row)
{
    static const QRegularExpression signs(QStringLiteral("<[^>]*>|[\u200e\u200f\u2068\u2069]"));
    QString text = textOf(row, "foundTitle").remove(signs);
    return text.replace(QStringLiteral("&gt;"), QStringLiteral(">")).replace(QStringLiteral("&lt;"), QStringLiteral("<"));
}

QList<QQuickItem *> found(const Desk &desk)
{
    QList<QQuickItem *> rows = desk.all("found");
    std::ranges::sort(rows, {}, [](const QQuickItem *row) { return row->property("index").toInt(); });
    return rows;
}

QStringList titles(const Desk &desk)
{
    QStringList names;
    for (QQuickItem *row : found(desk))
        names += plain(row);
    return names;
}

QQuickItem *rowOf(const Desk &desk, const QString &title)
{
    for (QQuickItem *row : found(desk)) {
        if (plain(row) == title)
            return row;
    }
    return nullptr;
}

/// The row that Enter would take.
QString chosen(const Desk &desk)
{
    for (QQuickItem *row : found(desk)) {
        if (row->property("isCurrent").toBool())
            return plain(row);
    }
    return {};
}

bool isOpen(const Desk &desk)
{
    const QQuickItem *palette = desk.item("palette");
    return palette && palette->isVisible();
}

/// Opens it and looks for something.
void look(const Desk &desk, const QString &text)
{
    desk.press(KeyP, Both);
    QVERIFY(isOpen(desk));
    write(desk, text);
}

void go(const Desk &desk)
{
    desk.press(KeyEnter, {}, Qt::Key_Return, QStringLiteral("\r"));
}

bool hasKeyboard(const Desk &desk)
{
    const TerminalView *view = desk.viewOf(desk.workspace->focused());
    return view && view->hasActiveFocus();
}

} // namespace

class PaletteTest : public QObject
{
    Q_OBJECT

private Q_SLOTS:
    void initTestCase() { prepareInterface(*qGuiApp, QLocale(QLocale::English)); }

    void aSavedCommandIsFilledInAndNotRun()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("touch made"));
        QTRY_VERIFY(QFile::exists(home.path("home/made")));
        QVERIFY(ready(desk));
        // What ran last is offered to be saved.
        look(desk, QStringLiteral("save a command"));
        QTRY_COMPARE(titles(desk).value(0), QStringLiteral("Save a command to use again"));
        go(desk);
        const QQuickItem *field = desk.item("commandField");
        QTRY_VERIFY(field->isVisible() && field->hasActiveFocus());
        QCOMPARE(field->property("text").toString(), QStringLiteral("touch made"));
        write(desk, QStringLiteral("touch {{اسم الملف}} {{second}}"));
        go(desk);
        QTRY_VERIFY(!desk.item("savedCommand")->isVisible());
        QTRY_VERIFY(hasKeyboard(desk));

        look(desk, QStringLiteral("second"));
        QTRY_VERIFY(!titles(desk).isEmpty());
        QTest::qWait(700);
        go(desk);
        QTRY_VERIFY(desk.item("savedCommand")->isVisible());
        QCOMPARE(desk.all("commandField").size(), 2);
        write(desk, QStringLiteral("one"));
        go(desk);
        write(desk, QStringLiteral("two"));
        QCOMPARE(desk.item("commandNote")->property("text").toString(), QStringLiteral("touch one two"));
        QTest::qWait(700);
        go(desk);
        QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me> touch one two"));
        QTest::qWait(300);
        QVERIFY(!QFile::exists(home.path("home/one")));
        desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QVERIFY(ready(desk));

        // One from before is saved with a key, and one without blanks needs no form.
        look(desk, QStringLiteral("touch made"));
        QTRY_VERIFY(!titles(desk).isEmpty());
        desk.press(31, Qt::ControlModifier, Qt::Key_S);
        QTRY_VERIFY(desk.item("commandDone")->isVisible());
        desk.click(desk.item("commandDone"));
        QTRY_COMPARE(desk.workspace->savedTexts(0).size(), 2);
        QTRY_VERIFY(hasKeyboard(desk));
    }

    void itOpensAndGivesTheKeyboardBack()
    {
        const Home home;
        const Desk desk;
        QVERIFY(desk.says(QStringLiteral("Search or run anything")));
        QVERIFY(!isOpen(desk));
        desk.press(KeyP, Both);
        QVERIFY(isOpen(desk));
        QVERIFY(desk.item("wanted")->hasActiveFocus());
        desk.press(1, {}, Qt::Key_Escape);
        QVERIFY(!isOpen(desk));
        QVERIFY(hasKeyboard(desk));
        desk.click(desk.item("barText"));
        QVERIFY(isOpen(desk));
        write(desk, QStringLiteral("abc"));
        desk.press(KeyP, Both);
        QVERIFY(!isOpen(desk));
        QVERIFY(hasKeyboard(desk));
        // It begins empty again.
        desk.press(KeyP, Both);
        QCOMPARE(desk.item("wanted")->property("text").toString(), QString());
        // A press beside it closes it.
        const QQuickItem *stage = desk.item("stage");
        QTest::mouseClick(desk.window, Qt::LeftButton, {}, stage->mapToScene({stage->width() - 30, stage->height() - 30}).toPoint());
        QVERIFY(!isOpen(desk));
        QVERIFY(hasKeyboard(desk));
        // Nothing of it reached the program.
        QTest::qWait(50);
        QVERIFY(!Desk::textOf(desk.view).contains(u'a'));
    }

    void everythingIsFound()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude", "00000000-0000-4000-8000-000000000001", "/srv/site", "أصلح ملف أحمد", "تمام");
        saveTalk(home, ".claude-work", "00000000-0000-4000-8000-000000000002", "/srv/other", "hello there", "قرأت ملف احمد");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.workspace->rename(desk.workspace->focused(), QStringLiteral("خادم أحمد"));
        type(desk, QStringLiteral("cat أحمد.txt"));
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("أحمد"));
        const QStringList all{QStringLiteral("خادم أحمد"), QStringLiteral("أصلح ملف أحمد"), QStringLiteral("hello there"),
                              QStringLiteral("cat أحمد.txt")};
        QTRY_COMPARE(titles(desk), all);
        QCOMPARE(chosen(desk), all[0]);
        // Where it fits is marked, and where it was said is told.
        QVERIFY(textOf(rowOf(desk, all[1]), "foundTitle").contains(QStringLiteral(">أحمد</")));
        QVERIFY(textOf(rowOf(desk, all[2]), "foundLine").contains(QStringLiteral(">احمد</")));
        QVERIFY(textOf(rowOf(desk, all[2]), "foundDetail").contains(QStringLiteral("other")));
        QVERIFY(textOf(rowOf(desk, all[1]), "foundTitle").contains(QChar(0x200f)));
        QVERIFY(textOf(rowOf(desk, all[3]), "foundTitle").contains(QChar(0x200e)));
        // Up and Down go around, and stay on what was chosen while more comes.
        desk.press(108, {}, Qt::Key_Down);
        QCOMPARE(chosen(desk), all[1]);
        desk.press(103, {}, Qt::Key_Up);
        desk.press(103, {}, Qt::Key_Up);
        QCOMPARE(chosen(desk), all[3]);
        desk.press(104, {}, Qt::Key_PageUp);
        QCOMPARE(chosen(desk), all[0]);
        desk.press(109, {}, Qt::Key_PageDown);
        QCOMPARE(chosen(desk), all[3]);
        write(desk, QStringLiteral(" zzz"));
        QTRY_COMPARE(titles(desk), QStringList());
        QTRY_VERIFY(desk.item("nothingFound")->isVisible());
    }

    void namesInWordsCannotAct()
    {
        const Home home;
        const Desk desk;
        desk.workspace->rename(desk.workspace->focused(), QStringLiteral("<img src=x> & <b>site</b>"));
        look(desk, QStringLiteral("site"));
        QTRY_VERIFY(!found(desk).isEmpty());
        QVERIFY(textOf(found(desk).constFirst(), "foundTitle").contains(QStringLiteral("&lt;img src=x&gt; &amp;")));
    }

    void aConversationGoesOn()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude-work", Id, home.folder("home/موقعي").toUtf8(), "fix the header", "done");
        const Desk desk;
        QVERIFY(ready(desk));
        const int first = desk.workspace->focused();
        look(desk, QStringLiteral("header"));
        // Enter comes sooner than the answer.
        go(desk);
        QTRY_VERIFY(!isOpen(desk));
        const int second = desk.workspace->focused();
        QVERIFY(second != first);
        QVERIFY(desk.shows(desk.viewOf(second), QStringLiteral("status idle")));
        QVERIFY(home.read("home/arguments").contains(QByteArray("--resume ") + Id));
        QVERIFY(home.read("home/arguments").contains(".claude-work"));
        // Now it runs here, so it is only shown.
        desk.workspace->show(first);
        look(desk, QStringLiteral("header"));
        QTRY_VERIFY(rowOf(desk, QStringLiteral("fix the header")));
        go(desk);
        QTRY_COMPARE(desk.workspace->focused(), second);
        QCOMPARE(desk.workspace->panes()->rowCount(), 2);
        QTRY_VERIFY(hasKeyboard(desk));
    }

    void withoutASessionThereIsWhatToBeginWith()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude-work", Id, home.folder("home/موقعي").toUtf8(), "fix the header", "done");
        const Desk desk;
        QVERIFY(ready(desk));
        const auto closeAll = [&] {
            while (desk.workspace->focused() > 0)
                desk.workspace->close(desk.workspace->focused());
            QTRY_VERIFY(desk.item("empty")->isVisible());
            QTRY_VERIFY(desk.item("firstSession")->hasActiveFocus());
        };
        const auto shown = [&](const char *name) {
            QList<QQuickItem *> rows = desk.all(name);
            rows.removeIf([](const QQuickItem *row) { return !row->isVisible(); });
            return rows;
        };
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("home/other")));
        closeAll();
        QTRY_COMPARE(shown("beginTalk").size(), 1);
        QCOMPARE(shown("beginProject").size(), 1);
        QVERIFY(textOf(shown("beginTalk").constFirst(), "beginTitle").contains(QStringLiteral("fix the header")));

        // Whoever types is looking for something.
        desk.press(0, {}, Qt::Key_unknown, QStringLiteral("h"));
        QVERIFY(isOpen(desk));
        QCOMPARE(desk.item("wanted")->property("text").toString(), QStringLiteral("h"));
        QTRY_VERIFY(rowOf(desk, QStringLiteral("fix the header")));
        QTest::keyClick(desk.window, Qt::Key_Escape);
        QVERIFY(!isOpen(desk));
        QTRY_VERIFY(desk.item("firstSession")->hasActiveFocus());
        QTRY_COMPARE(shown("beginTalk").size(), 1);

        // With the keys, from the buttons down to the lists.
        for (int step = 0; step < 3; ++step)
            QTest::keyClick(desk.window, Qt::Key_Down);
        QVERIFY(shown("beginProject").constFirst()->hasActiveFocus());
        QTest::keyClick(desk.window, Qt::Key_Return);
        QTRY_VERIFY(hasKeyboard(desk));
        QCOMPARE(desk.workspace->folderOf(desk.workspace->focused()), home.path("home/other"));

        closeAll();
        QTRY_COMPARE(shown("beginTalk").size(), 1);
        desk.settle(shown("beginTalk").constFirst());
        desk.click(shown("beginTalk").constFirst());
        QTRY_VERIFY(desk.workspace->focused() > 0);
        QVERIFY(desk.shows(desk.viewOf(desk.workspace->focused()), QStringLiteral("status idle")));
        QVERIFY(home.read("home/arguments").contains(QByteArray("--resume ") + Id));
    }

    void aCommandIsPutAndNeverRun()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("echo x >> ran"));
        QTRY_COMPARE(home.read("home/ran"), "x\n");
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("ran"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("echo x >> ran"));
        // Twice, as a finger does that is not sure of the first time.
        go(desk);
        go(desk);
        QVERIFY(!isOpen(desk));
        QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me> echo x >> ran"));
        QTest::qWait(500);
        QCOMPARE(home.read("home/ran"), "x\n");
        // Later, Enter is the person's own.
        go(desk);
        QTRY_COMPARE(home.read("home/ran"), "x\nx\n");
    }

    void actionsAreFoundInBothLanguagesAndDone()
    {
        const Home home;
        const Desk desk;
        look(desk, QStringLiteral("new ses"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("New session"));
        QVERIFY(textOf(found(desk).constFirst(), "foundKeys").contains(QStringLiteral("Ctrl+Shift+T")));
        // Whoever thinks of its Arabic name finds it, too.
        desk.press(1, {}, Qt::Key_Escape);
        look(desk, QStringLiteral("جلسة جديدة"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("New session"));
        go(desk);
        QCOMPARE(desk.workspace->panes()->rowCount(), 2);
        QVERIFY(!isOpen(desk));
        QTRY_VERIFY(hasKeyboard(desk));
        // An act of the session with the keyboard.
        const double size = desk.view->textSize();
        look(desk, QStringLiteral("bigger"));
        go(desk);
        QCOMPARE(desk.view->textSize(), size + 1);
        // One that the window asks about.
        look(desk, QStringLiteral("close the ses"));
        go(desk);
        QTRY_COMPARE(desk.workspace->panes()->rowCount(), 1);
        // One without keys, for whoever has no mouse.
        look(desk, QStringLiteral("rename"));
        go(desk);
        write(desk, QStringLiteral("server"));
        go(desk);
        QCOMPARE(desk.workspace->panes()->rows()[0].name, QStringLiteral("server"));
        QVERIFY(hasKeyboard(desk));
    }

    void theKeyForSwitchingFindsSessionsAndProjectsOnly()
    {
        const Home home;
        const Desk desk;
        const int first = desk.workspace->focused();
        desk.workspace->rename(first, QStringLiteral("server"));
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("home/new site")));
        desk.press(KeyK, Both);
        QVERIFY(isOpen(desk));
        QCOMPARE(titles(desk), QStringList({QStringLiteral("Commands"), QStringLiteral("server"), QStringLiteral("new site")}));
        write(desk, QStringLiteral("new"));
        QCOMPARE(titles(desk), QStringList({QStringLiteral("Commands"), QStringLiteral("new site")}));
        // A project opens a session there.
        desk.press(108, {}, Qt::Key_Down);
        go(desk);
        QCOMPARE(desk.workspace->panes()->rowCount(), 3);
        desk.press(KeyK, Both);
        write(desk, QStringLiteral("serv"));
        go(desk);
        QCOMPARE(desk.workspace->focused(), first);
    }

    void otherKeysOfTheWindowCloseIt()
    {
        const Home home;
        const Desk desk;
        look(desk, QStringLiteral("x"));
        desk.press(KeyT, Both);
        QVERIFY(!isOpen(desk));
        QCOMPARE(desk.workspace->panes()->rowCount(), 2);
        QTRY_VERIFY(hasKeyboard(desk));
    }

    /// Last, because the language stays.
    void inArabicItMirrors()
    {
        prepareInterface(*qGuiApp, QLocale(QLocale::Arabic, QLocale::Syria));
        const Home home;
        const Desk desk;
        look(desk, QStringLiteral("جلسة جديدة"));
        QTRY_VERIFY(!found(desk).isEmpty());
        QCOMPARE(chosen(desk), QStringLiteral("جلسة جديدة"));
        desk.settle(desk.item("paletteCard"));
        const auto place = [&](const char *name) { return Desk::centre(Desk::in(found(desk).constFirst(), name)).x(); };
        QVERIFY(place("foundTitle") > place("foundKeys"));
        // The English name finds it as well.
        desk.press(1, {}, Qt::Key_Escape);
        look(desk, QStringLiteral("new session"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("جلسة جديدة"));
    }
};

QTEST_MAIN(PaletteTest)
#include "tst_palette.moc"
