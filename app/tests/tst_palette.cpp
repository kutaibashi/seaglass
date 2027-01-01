#include <QGuiApplication>
#include <QProcess>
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

/// What the side beside the list says there, or nothing.
QString shows(const Desk &desk, const char *name)
{
    return textOf(desk.item("preview"), name);
}

/// What stands above the rows, in their order.
QStringList headings(const Desk &desk)
{
    QStringList names;
    for (QQuickItem *row : found(desk)) {
        if (const QString name = textOf(row, "foundHeading"); !name.isEmpty())
            names += name;
    }
    return names;
}

/// The kinds with their numbers, as they stand in the bar.
QStringList kinds(const Desk &desk)
{
    QStringList names;
    for (const QQuickItem *kind : desk.all("kind"))
        names += kind->property("about").toMap().value(QStringLiteral("text")).toString() + u' '
            + QString::number(kind->property("about").toMap().value(QStringLiteral("count")).toInt());
    return names;
}

QStringList deeds(const Desk &desk)
{
    QStringList names;
    for (const QQuickItem *deed : desk.all("deed"))
        names += deed->property("text").toString();
    return names;
}

void commit(const QString &folder)
{
    for (const QStringList &words : {QStringList{QStringLiteral("init"), QStringLiteral("-q")}, QStringList{QStringLiteral("add"), QStringLiteral("-A")}})
        QCOMPARE(QProcess::execute(QStringLiteral("git"), QStringList{QStringLiteral("-C"), folder} + words), 0);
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

/// A conversation with Codex: begun at its prompt, or by a command that asked it.
void saveCodex(const Home &home, const QByteArray &id, bool byCommand, const QByteArray &folder, const QByteArray &question)
{
    const auto line = [](const QByteArray &kind, const QByteArray &payload) {
        return "{\"timestamp\":\"2026-12-20T10:00:00.000Z\",\"type\":\"" + kind + "\",\"payload\":" + payload + "}\n";
    };
    const auto said = [&](const QByteArray &who, const QByteArray &text) {
        return line("event_msg", "{\"type\":\"item_completed\",\"item\":{\"type\":\"" + who + "\",\"content\":[{\"type\":\"text\",\"text\":\"" + text + "\"}]}}");
    };
    const QByteArray from = byCommand ? "\"exec\",\"originator\":\"codex_exec\"" : "\"vscode\",\"originator\":\"codex-tui\"";
    home.write(("home/.codex/sessions/2026/12/20/rollout-2026-12-20T10-00-00-" + id + ".jsonl").constData(),
               line("session_meta", "{\"cwd\":\"" + folder + "\",\"source\":" + from + "}") + said("UserMessage", question)
                   + said("AgentMessage", "It is **mended**.") + line("event_msg", "{\"type\":\"task_complete\",\"last_agent_message\":\"x\"}"));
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
        const int first = desk.workspace->focused();
        type(desk, QStringLiteral("cat أحمد.txt"));
        QVERIFY(ready(desk));
        // The one with the keyboard fits as well, but one is there already.
        desk.workspace->act(Workspace::Act::NewSession);
        desk.workspace->rename(first, QStringLiteral("server أحمد"));
        desk.workspace->rename(desk.workspace->focused(), QStringLiteral("خادم أحمد"));
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("أحمد"));
        const QStringList all{QStringLiteral("server أحمد"), QStringLiteral("أصلح ملف أحمد"), QStringLiteral("hello there"),
                              QStringLiteral("cat أحمد.txt")};
        QTRY_COMPARE(titles(desk), all);
        QCOMPARE(chosen(desk), all[0]);
        // Where it fits is marked, and where it was said is told.
        QVERIFY(textOf(rowOf(desk, all[1]), "foundTitle").contains(QStringLiteral(">أحمد</")));
        QVERIFY(textOf(rowOf(desk, all[2]), "foundDetail").contains(QStringLiteral("other")));
        QVERIFY(textOf(rowOf(desk, all[1]), "foundTitle").contains(QChar(0x200f)));
        QVERIFY(textOf(rowOf(desk, all[3]), "foundTitle").contains(QChar(0x200e)));
        // Up and Down go around, and stay on what was chosen while more comes.
        desk.press(108, {}, Qt::Key_Down);
        QCOMPARE(chosen(desk), all[1]);
        desk.press(108, {}, Qt::Key_Down);
        QTRY_VERIFY(shows(desk, "previewLine").contains(QStringLiteral(">احمد</")));
        for (int time = 0; time < 3; ++time)
            desk.press(103, {}, Qt::Key_Up);
        QCOMPARE(chosen(desk), all[3]);
        desk.press(104, {}, Qt::Key_PageUp);
        QCOMPARE(chosen(desk), all[0]);
        desk.press(109, {}, Qt::Key_PageDown);
        QCOMPARE(chosen(desk), all[3]);
        write(desk, QStringLiteral(" zzz"));
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("Start Claude with “أحمد zzz”")));
        // Of one kind only, there is nothing else to do.
        desk.press(15, {}, Qt::Key_Tab);
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("Start Claude with “أحمد zzz”")));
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

    void aCallStandsBehindTheChatsAndIsRead()
    {
        const Home home;
        prepare(home);
        // The real one must not start here.
        home.write("home/bin/codex", "#!/bin/bash\nread -r _\n");
        QFile::setPermissions(home.path("home/bin/codex"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        const QByteArray folder = home.folder("home/garden").toUtf8();
        saveCodex(home, "0199c001-0000-7000-8000-000000000001", false, folder, "Mend the gate");
        saveCodex(home, "0199c001-0000-7000-8000-000000000002", true, folder, "Look at the gate");
        const Desk desk;
        QVERIFY(ready(desk));
        // Only the chat is one of the person's, and says with whom.
        QTRY_COMPARE_WITH_TIMEOUT(desk.all("earlierTalk").size(), 1, 8000);
        QCOMPARE(desk.item("earlierTalk")->property("text").toString(), QStringLiteral("Mend the gate"));
        QVERIFY(desk.item("earlierMark")->isVisible());
        QCOMPARE(desk.item("earlierMark")->property("assistant").toString(), QStringLiteral("codex"));

        look(desk, QStringLiteral("gate"));
        QTRY_COMPARE(titles(desk), QStringList({QStringLiteral("Mend the gate"), QStringLiteral("Look at the gate")}));
        QCOMPARE(textOf(found(desk)[0], "foundNote"), QString());
        QCOMPARE(textOf(found(desk)[1], "foundNote"), QStringLiteral("call"));
        QTRY_COMPARE(deeds(desk), QStringList({QStringLiteral("Go on with it"), QStringLiteral("Only read it")}));
        desk.press(108, {}, Qt::Key_Down);
        QTRY_COMPARE(deeds(desk), QStringList({QStringLiteral("Read it"), QStringLiteral("Go on with it")}));
        QTRY_COMPARE(shows(desk, "previewSaid").remove(QChar(0x200e)), QStringLiteral("It is mended."));
        const int before = desk.workspace->focused();
        go(desk);
        const auto isRead = [&] {
            const QQuickItem *reading = desk.item("reading");
            return reading && reading->isVisible();
        };
        QTRY_VERIFY(isRead());
        QCOMPARE(desk.workspace->focused(), before);

        // The chat goes on in a session of its own.
        look(desk, QStringLiteral("mend"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("Mend the gate"));
        go(desk);
        QTRY_VERIFY(desk.workspace->focused() != before);
        const auto screen = [&] {
            const TerminalView *view = desk.viewOf(desk.workspace->focused());
            return view ? textRows(view).join(QString()) : QString();
        };
        QTRY_VERIFY_WITH_TIMEOUT(screen().contains(QStringLiteral("codex resume 0199c001-0000-7000-8000-000000000001")), 8000);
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

    void aServerIsFoundAndItsSessionHasASign()
    {
        const Home home;
        prepare(home);
        home.write("home/.ssh/config", "Host web\n  HostName web.example.org\n  User me\nHost *\n  User x\n");
        home.write("home/bin/ssh", "#!/bin/bash\necho \"at $1\" >> ~/went\nread -r line\n");
        QFile::setPermissions(home.path("home/bin/ssh"), QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
        const Desk desk;
        QVERIFY(ready(desk));
        // Not everybody has some, so nobody sees them unasked.
        look(desk, QStringLiteral("example.org"));
        QTest::qWait(300);
        QVERIFY(!rowOf(desk, QStringLiteral("web")));
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QVERIFY(desk.workspace->changeSetting(QStringLiteral("servers"), QStringLiteral("true")));
        QTRY_VERIFY(desk.workspace->extras().contains(QStringLiteral("servers")));
        look(desk, QStringLiteral("example.org"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("web"));
        go(desk);
        QTRY_COMPARE(textRows(desk.view).last(), QStringLiteral("me> ssh web"));
        QVERIFY(!QFile::exists(home.path("home/went")));
        const auto sign = [&] { return desk.in(desk.row(desk.workspace->focused()), "rowIcon")->property("onServer").toBool(); };
        QVERIFY(!sign());
        // An Enter right after it would be the second press of an unsure finger.
        QTest::qWait(500);
        go(desk);
        QTRY_COMPARE(home.read("home/went"), "at web\n");
        QTRY_VERIFY(sign());
        look(desk, QStringLiteral("ssh web"));
        QTRY_VERIFY(!found(desk).isEmpty() && desk.in(found(desk).constFirst(), "foundIcon")->property("onServer").toBool());
        desk.press(1, {}, Qt::Key_Escape, QStringLiteral("\x1b"));
        QTRY_VERIFY(!isOpen(desk) && hasKeyboard(desk));
        QTest::qWait(600);
        go(desk);
        QTRY_VERIFY(!sign());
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
        // The one with the keyboard is no place to go to.
        QCOMPARE(titles(desk), QStringList({QStringLiteral("server"), QStringLiteral("new site")}));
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

    void whereOneWasComesFirst()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude", "00000000-0000-4000-8000-000000000001", "/srv/site", "an old one", "done");
        const Desk desk;
        QVERIFY(ready(desk));
        Workspace &work = *desk.workspace;
        const auto open = [&](const char *name) {
            work.act(Workspace::Act::NewSession);
            work.rename(work.focused(), QString::fromLatin1(name));
            return work.focused();
        };
        work.rename(work.focused(), QStringLiteral("one"));
        const int two = open("two");
        const int three = open("three");
        work.show(two);
        work.show(three);
        desk.press(KeyP, Both);
        QTRY_COMPARE(titles(desk).first(3), QStringList({QStringLiteral("two"), QStringLiteral("one"), QStringLiteral("an old one")}));
        QCOMPARE(headings(desk).first(2), QStringList({QStringLiteral("Go back to"), QStringLiteral("Earlier conversations")}));
        QCOMPARE(deeds(desk), QStringList(QStringLiteral("Go there")));
        go(desk);
        QCOMPARE(work.focused(), two);
        // And back again.
        desk.press(KeyP, Both);
        QCOMPARE(chosen(desk), QStringLiteral("three"));
        go(desk);
        QCOMPARE(work.focused(), three);
    }

    void anOpenConversationStandsOnce()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude", Id, home.path("home").toUtf8(), "fix the header", "The header is **fixed**.");
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QVERIFY(Desk::shows(desk.view, QStringLiteral("status idle")));
        const int first = desk.workspace->focused();
        QTRY_VERIFY(desk.workspace->runsClaude(first));
        desk.workspace->rename(first, QStringLiteral("header"));
        desk.press(KeyP, Both);
        // What the session here offers, and nothing that is open.
        QTRY_VERIFY(headings(desk).contains(QStringLiteral("In this session")));
        QVERIFY(titles(desk).contains(QStringLiteral("Your messages in this conversation")));
        QTest::qWait(300);
        QVERIFY(!headings(desk).contains(QStringLiteral("Earlier conversations")));
        write(desk, QStringLiteral("header"));
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("header")));
        // Beside it stands what was said last, and both things one can do.
        QTRY_COMPARE(shows(desk, "previewAsked").remove(QChar(0x200e)), QStringLiteral("fix the header"));
        QVERIFY(shows(desk, "previewSaid").contains(QStringLiteral("fixed")));
        QCOMPARE(deeds(desk), QStringList({QStringLiteral("Go there"), QStringLiteral("Read the reply")}));
        desk.settle(desk.all("deed").last());
        desk.click(desk.all("deed").last());
        QTRY_VERIFY(desk.item("reading")->isVisible());
        QVERIFY(!isOpen(desk));
    }

    void aCommandShowsAllThatIsKnownOfIt()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("ls /rare"));
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("rare"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("ls /rare"));
        const auto facts = [&] {
            QStringList told;
            for (const char *name : {"factName", "factValue"}) {
                for (const QQuickItem *fact : desk.all(name))
                    told += fact->property("text").toString().remove(QChar(0x2068)).remove(QChar(0x2069));
            }
            return told;
        };
        QTRY_VERIFY(facts().contains(QStringLiteral("failed, code 2")));
        QVERIFY(facts().contains(QStringLiteral("Took")) && facts().contains(QStringLiteral("~")));
        QCOMPARE(deeds(desk), QStringList({QStringLiteral("Put it at the prompt"), QStringLiteral("Save it")}));
    }

    void tabGoesThroughTheKinds()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude", "00000000-0000-4000-8000-000000000001", "/srv/site", "a bigger header", "done");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.press(KeyP, Both);
        QCOMPARE(kinds(desk), QStringList({QStringLiteral("All 0"), QStringLiteral("Sessions 0"), QStringLiteral("Actions 0"), QStringLiteral("Settings 0"),
                                           QStringLiteral("Conversations 0"), QStringLiteral("Commands 0"), QStringLiteral("Files 0")}));
        write(desk, QStringLiteral("bigger"));
        QTRY_COMPARE(kinds(desk).value(4), QStringLiteral("Conversations 1"));
        QCOMPARE(kinds(desk).value(2), QStringLiteral("Actions 1"));
        QCOMPARE(titles(desk).size(), 2);
        // Backwards from all come the files, and forwards all again.
        desk.press(15, Qt::ShiftModifier, Qt::Key_Backtab);
        desk.press(15, {}, Qt::Key_Tab);
        QTRY_COMPARE(titles(desk).size(), 2);
        for (int time = 0; time < 4; ++time)
            desk.press(15, {}, Qt::Key_Tab);
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("a bigger header")));
        // Of one kind, no heading is needed. A press chooses a kind, too.
        QVERIFY(headings(desk).isEmpty());
        desk.click(desk.all("kind")[2]);
        QTRY_COMPARE(titles(desk).size(), 1);
        QVERIFY(titles(desk).constFirst() != QStringLiteral("a bigger header"));
        QVERIFY(desk.item("wanted")->hasActiveFocus());
    }

    void aSettingIsChangedWhereItIsFound()
    {
        const Home home;
        const Desk desk;
        look(desk, QStringLiteral("solid panels"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("Solid panels"));
        const auto value = [&] { return textOf(found(desk).constFirst(), "foundNote"); };
        QCOMPARE(value(), QStringLiteral("off"));
        QVERIFY(!shows(desk, "previewSay").isEmpty());
        go(desk);
        QTRY_COMPARE(value(), QStringLiteral("on"));
        QVERIFY(home.read("config/seaglass/settings.toml").contains("solid_panels = true"));
        QVERIFY(isOpen(desk));
        desk.click(desk.item("previewSwitch"));
        QTRY_COMPARE(value(), QStringLiteral("off"));
        // One of several: Enter takes the next, a press the one it means.
        const auto type = [&](const QString &words) {
            desk.press(1, {}, Qt::Key_Escape);
            look(desk, words);
        };
        type(QStringLiteral("lines for each"));
        QTRY_VERIFY(desk.item("previewPicker") && desk.item("previewPicker")->isVisible());
        const int lines = desk.workspace->property("rowLines").toInt();
        go(desk);
        QTRY_COMPARE(desk.workspace->property("rowLines").toInt(), lines % 3 + 1);
        // The other key shows it among the others.
        desk.press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r"));
        QTRY_VERIFY(!isOpen(desk));
        QTRY_VERIFY(desk.item("rowLines")->hasActiveFocus());
    }

    void aFileOpensOrGoesIntoTheMessage()
    {
        const Home home;
        prepare(home);
        home.write("home/site/src/header.ts", "export const height = 46;\n");
        home.write("home/site/a header.txt", "x");
        home.write("home/site/ignored/header.log", "x");
        home.write("home/site/.gitignore", "ignored/\n");
        commit(home.path("home/site"));
        const Desk desk;
        QVERIFY(ready(desk));
        desk.workspace->addProject(QUrl::fromLocalFile(home.path("home/site")));
        QVERIFY(ready(desk));
        look(desk, QStringLiteral("header"));
        QTRY_COMPARE(titles(desk), QStringList({QStringLiteral("header.ts"), QStringLiteral("a header.txt")}));
        QTRY_VERIFY(shows(desk, "previewText").contains(QStringLiteral("height = 46")));
        go(desk);
        QTRY_VERIFY(home.read("edited").endsWith("site/src/header.ts"));
        // Without Claude its path goes to the prompt.
        const auto put = [&] { desk.press(KeyEnter, Qt::ControlModifier, Qt::Key_Return, QStringLiteral("\r")); };
        look(desk, QStringLiteral("a header.txt"));
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("a header.txt")));
        put();
        QTRY_COMPARE(textRows(desk.viewOf(desk.workspace->focused())).last(), QStringLiteral("me> 'a header.txt'"));
        desk.press(46, Qt::ControlModifier, Qt::Key_C, QStringLiteral("\x03"));
        QVERIFY(ready(desk));
        type(desk, QStringLiteral("CLAUDE_CONFIG_DIR=~/.claude claude"));
        QTRY_VERIFY(desk.workspace->runsClaude(desk.workspace->focused()));
        look(desk, QStringLiteral("header.ts"));
        QTRY_COMPARE(chosen(desk), QStringLiteral("header.ts"));
        put();
        QQuickItem *panel = desk.panel(desk.workspace->focused());
        QTRY_VERIFY(Desk::in(panel, "writingText"));
        QTRY_COMPARE(Desk::in(panel, "writingText")->property("text").toString(), QStringLiteral("@src/header.ts "));
    }

    void whereNothingFitsClaudeBegins()
    {
        const Home home;
        prepare(home);
        const Desk desk;
        QVERIFY(ready(desk));
        desk.workspace->addProject(QUrl::fromLocalFile(home.folder("home/site")));
        QVERIFY(ready(desk));
        const int before = desk.workspace->focused();
        desk.workspace->setAccount(desk.workspace->projectNumberOf(before), home.path("home/.claude-work"));
        look(desk, QStringLiteral("أصلح القائمة الجانبية"));
        QTRY_COMPARE(titles(desk), QStringList(QStringLiteral("Start Claude with “أصلح القائمة الجانبية”")));
        QTRY_COMPARE(headings(desk), QStringList(QStringLiteral("Nothing fits. You can still")));
        go(desk);
        QTRY_VERIFY(desk.workspace->focused() != before);
        const int session = desk.workspace->focused();
        QVERIFY(desk.shows(desk.viewOf(session), QStringLiteral("status idle")));
        QCOMPARE(desk.workspace->folderOf(session), home.path("home/site"));
        // The words wait for the person, who sends them.
        const auto field = [&] { return Desk::in(desk.panel(session), "writingText"); };
        QTRY_VERIFY(field() && field()->isVisible());
        QTRY_COMPARE(field()->property("text").toString(), QStringLiteral("أصلح القائمة الجانبية"));
        QTest::qWait(300);
        QVERIFY(!Desk::textOf(desk.viewOf(session)).contains(QStringLiteral("القائمة")));
    }

    void whatIsChosenOftenComesFirst()
    {
        const Home home;
        const Desk desk;
        look(desk, QStringLiteral("text"));
        QTRY_VERIFY(titles(desk).size() > 2);
        const auto place = [&] { return titles(desk).indexOf(QStringLiteral("Smaller text")); };
        const auto before = place();
        QVERIFY(before != 0);
        for (int time = 0; time < 2; ++time) {
            desk.press(1, {}, Qt::Key_Escape);
            look(desk, QStringLiteral("smaller text"));
            QTRY_COMPARE(chosen(desk), QStringLiteral("Smaller text"));
            go(desk);
        }
        look(desk, QStringLiteral("text"));
        QTRY_COMPARE(place(), 0);
        // Clearing what is known forgets it, too.
        desk.press(1, {}, Qt::Key_Escape);
        desk.workspace->clearSearch();
        look(desk, QStringLiteral("text"));
        QTRY_COMPARE(place(), before);
    }

    void inANarrowWindowTheListStandsAlone()
    {
        const Home home;
        prepare(home);
        saveTalk(home, ".claude", "00000000-0000-4000-8000-000000000001", "/srv/site", "hello there", "the header is wrong");
        const Desk desk;
        QVERIFY(ready(desk));
        desk.window->resize(640, 600);
        QTRY_COMPARE(desk.window->width(), 640);
        look(desk, QStringLiteral("header"));
        QTRY_VERIFY(rowOf(desk, QStringLiteral("hello there")));
        QVERIFY(!desk.item("preview")->isVisible());
        // It says itself why it fits.
        QVERIFY(textOf(rowOf(desk, QStringLiteral("hello there")), "foundLine").contains(QStringLiteral(">header</")));
        QCOMPARE(deeds(desk), QStringList({QStringLiteral("Go on with it"), QStringLiteral("Only read it")}));
        const QQuickItem *card = desk.item("paletteCard");
        QVERIFY(card->x() >= 0 && card->x() + card->width() <= 640);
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
